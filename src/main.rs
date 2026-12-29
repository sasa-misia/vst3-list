//! Command line of vst3-list: prints a summary and writes the lists.
use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use vst3_list::backup::{self, BEFORE_MOVING, Control};
use vst3_list::dependencies::{self, Inventory, Vendor};
use vst3_list::export::{self, OutputFormat};
use vst3_list::files::{counted, human_size, printable};
use vst3_list::model::Scan;
use vst3_list::places::{self, Places};
use vst3_list::{restore, scan};

/// Like `println!`, which would end the program when the reader has read enough (`vst3-list | head`).
macro_rules! say {
    ($($text:tt)*) => {
        print_line(&printable_lines(&format!($($text)*)))?
    };
}

/// The names of plugins and those in a backup were written by others.
fn printable_lines(text: &str) -> String {
    text.split('\n').map(printable).collect::<Vec<_>>().join("\n")
}

/// Any failure but a reader that stopped is an error: a list cut by a full disk must not look complete.
fn print_line(text: &str) -> Result<()> {
    match writeln!(std::io::stdout(), "{text}") {
        Err(error) if error.kind() != std::io::ErrorKind::BrokenPipe => Err(error).context("Cannot print"),
        _ => Ok(()),
    }
}

/// Lists the installed VST plugins by reading their metadata. Nothing is changed unless you use
/// "backup" or "restore" with --apply.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[command(flatten)]
    list: ListOptions,
}

#[derive(Args)]
struct ListOptions {
    /// Plugin folder, repeat it for more; the same order counts for a restore [default: the standard VST3 folders of this system]
    #[arg(long, short, global = true)]
    folder: Vec<PathBuf>,
    /// Where to write the lists [default: the folder "vst3-lists" next to this program]
    #[arg(long, short)]
    out: Option<PathBuf>,
    /// Files to write
    #[arg(long, value_delimiter = ',', default_value = "xlsx")]
    format: Vec<OutputFormat>,
}

#[derive(Subcommand)]
enum Command {
    /// Show what plugins need outside their folder (read only)
    Inventory {
        /// Print everything as JSON
        #[arg(long)]
        json: bool,
    },
    /// Copy plugins, their data and registry keys into a folder (experimental)
    Backup {
        /// Backup folder
        #[arg(long)]
        to: PathBuf,
        /// Only this vendor (repeat it for more)
        #[arg(long)]
        vendor: Vec<String>,
        /// Only this plugin, with the data of its vendor (repeat it for more)
        #[arg(long)]
        plugin: Vec<String>,
        /// Also this folder of samples, wherever it is (repeat it for more)
        #[arg(long)]
        library: Vec<PathBuf>,
        /// Also copy folders whose match with the vendor is only probable
        #[arg(long)]
        include_possible: bool,
        /// Copy for real: without it, only the preview is shown
        #[arg(long)]
        apply: bool,
    },
    /// Put a backup in place on this computer, keeping the files that already exist (experimental)
    Restore {
        /// Backup folder
        #[arg(long)]
        from: PathBuf,
        /// Folder for the sample libraries of the backup, each in its own folder inside it
        #[arg(long)]
        libraries_to: Option<PathBuf>,
        /// Copy for real: without it, only the preview is shown
        #[arg(long)]
        apply: bool,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let folders = places::plugin_folders(cli.list.folder);
    let places = Places::detect(&folders);
    match cli.command {
        None => {
            let out = cli.list.out.map_or_else(export::default_folder, Ok)?;
            // before the scan, which takes long: better to know now
            std::fs::create_dir_all(&out)
                .with_context(|| format!("Cannot write in {}: choose a folder with --out", out.display()))?;
            let scan = scan_with_progress(&folders)?;
            // before printing: the lists are there also when the output cannot be written
            let written = export::write(&scan, &out, &cli.list.format)?;
            print_summary(&scan)?;
            for path in written {
                say!("Written: {}", path.display());
            }
        }
        Some(Command::Inventory { json }) => {
            let inventory = dependencies::inventory(&scan_with_progress(&folders)?, &places);
            if json {
                print_line(&serde_json::to_string_pretty(&inventory)?)?;
            } else {
                print_inventory(&inventory)?;
            }
        }
        Some(Command::Backup { to, vendor, plugin, library, include_possible, apply }) => {
            say!("{}", backup::EXPERIMENTAL);
            // before the scan, which takes long
            let with_libraries = places.clone().with_libraries(&library)?;
            let inventory = dependencies::inventory(&scan_with_progress(&folders)?, &places);
            let chosen = inventory.only(&inventory.choose(&vendor, &plugin)?);
            let chosen: Vec<&Vendor> = chosen.iter().collect();
            let mut plan = backup::plan(&chosen, &with_libraries, include_possible);
            plan.not_copied.extend(inventory.errors.iter().map(|error| format!("Not readable: {error}")));
            say!(
                "{} of {}, {}, {}, {}",
                counted(chosen.iter().map(|vendor| vendor.chosen).sum(), "plugin"),
                counted(plan.vendors.len(), "vendor"),
                counted(plan.files.len(), "file"),
                human_size(plan.size()),
                counted(plan.registry.len(), "registry value")
            );
            if !apply {
                print_list("Would not be copied", &plan.not_copied)?;
                print_list(BEFORE_MOVING, &inventory.before_moving)?;
                say!("Preview only. Add --apply to copy.");
                return Ok(());
            }
            let manifest = with_byte_progress(|control| backup::run(plan, &to, control))?;
            say!("Copied {} to {}", counted(manifest.files.len(), "file"), to.display());
            print_list("Not copied", &manifest.not_copied)?;
            print_list(BEFORE_MOVING, &inventory.before_moving)?;
            say!("The backup may contain licences and account data: keep it private.");
            if manifest.failed > 0 {
                bail!("The backup is not complete: {} not copied", counted(manifest.failed, "file"));
            }
        }
        Some(Command::Restore { from, libraries_to, apply }) => {
            restore_command(&from, libraries_to.as_deref(), apply, &places)?
        }
    }
    Ok(())
}

fn restore_command(from: &Path, libraries_to: Option<&Path>, apply: bool, places: &Places) -> Result<()> {
    say!("{}", backup::EXPERIMENTAL);
    let libraries_to =
        libraries_to.map(std::path::absolute).transpose().context("Folder of the libraries")?;
    let plan = restore::plan(restore::load(from)?, places, libraries_to.as_deref())?;
    print_list("Sample libraries in this backup (--libraries-to says where they go)", &plan.libraries)?;
    say!(
        "{} to create ({}), {} already there, {}",
        counted(plan.create.len(), "file"),
        human_size(plan.size()),
        plan.already_there,
        counted(plan.registry.len(), "registry value")
    );
    let destinations: Vec<String> = plan.destinations.iter().cloned().collect();
    print_list("Would write in", &destinations)?;
    print_list("Kept, because different on this computer", &display(&plan.different))?;
    print_list("Cannot be restored", &plan.refused)?;
    if !apply {
        say!("Preview only. Add --apply to copy.");
        return Ok(());
    }
    let report = with_byte_progress(|control| Ok(restore::run(plan, from, control)))?;
    say!(
        "Created {} and {} ({} already present, kept)",
        counted(report.files, "file"),
        counted(report.registry_values, "registry value"),
        report.registry_kept
    );
    print_list("Errors (system folders need a terminal opened as administrator)", &report.errors)?;
    if !report.errors.is_empty() {
        bail!("The restore is not complete");
    }
    Ok(())
}

fn scan_with_progress(folders: &[PathBuf]) -> Result<Scan> {
    let show = std::io::stderr().is_terminal();
    let result = scan::scan(
        folders,
        &scan::Progress {
            step: &|done, total| {
                if show {
                    eprint!("\rReading plugins: {done}/{total}");
                }
            },
        },
    );
    if show {
        eprintln!();
    }
    result
}

fn with_byte_progress<T>(work: impl FnOnce(&Control) -> Result<T>) -> Result<T> {
    let show = std::io::stderr().is_terminal();
    let result = work(&Control {
        cancelled: &AtomicBool::new(false),
        step: &|done, total| {
            if show {
                eprint!("\rCopying: {} of {}   ", human_size(done), human_size(total));
                // progress is cosmetic: a closed terminal must not stop the copy
                let _ = std::io::stderr().flush();
            }
        },
    });
    if show {
        eprintln!();
    }
    result
}

fn print_summary(scan: &Scan) -> Result<()> {
    let count =
        |test: &dyn Fn(&vst3_list::model::Plugin) -> bool| scan.plugins.iter().filter(|p| test(p)).count();
    say!("{} in {}", counted(scan.plugins.len(), "plugin"), display(&scan.roots).join(", "));
    // with folders not read, listed below, the plugins may be there
    if scan.plugins.is_empty() && scan.errors.is_empty() {
        say!("Are your plugins in another folder? Choose it with --folder");
    }
    say!("  with a declared version: {}", count(&|p| p.version.is_some()));
    say!("  with a declared vendor:  {}", count(&|p| p.declared_vendor.is_some()));
    say!("  to check:                {}", count(&|p| p.issues.iter().any(|issue| issue.is_problem())));
    say!("  other files:             {}", scan.extra_files.len());
    print_list("Folders not read", &scan.errors)
}

fn print_inventory(inventory: &Inventory) -> Result<()> {
    for vendor in &inventory.vendors {
        if vendor.folders.is_empty() && vendor.registry_keys.is_empty() {
            continue;
        }
        say!(
            "{} ({}, {} of data)",
            vendor.name,
            counted(vendor.plugins.len(), "plugin"),
            human_size(vendor.data_size())
        );
        for folder in &vendor.folders {
            let mark = if folder.certain { "folder  " } else { "possible" };
            say!("  {mark}  {} ({})", folder.path.display(), human_size(folder.size));
        }
        for (hive, key) in &vendor.registry_keys {
            say!("  registry  {hive}\\{key}");
        }
        for path in &vendor.external_content {
            say!("  elsewhere {}", path.display());
        }
    }
    let alone =
        inventory.vendors.iter().filter(|v| v.folders.is_empty() && v.registry_keys.is_empty()).count();
    say!("\nVendors with nothing outside the plugin folder: {alone}");
    say!("Plugins that need the Microsoft Visual C++ runtime: {}", inventory.need_vc_runtime.len());
    print_list("Licence managers to install again and sign in to", &inventory.licence_managers)?;
    let missing: Vec<String> =
        inventory.missing_libraries.iter().map(|(plugin, dll)| format!("{plugin}: {dll}")).collect();
    print_list(BEFORE_MOVING, &inventory.before_moving)?;
    print_list("Libraries not found on this computer", &missing)?;
    print_list("Not readable", &inventory.errors)
}

fn display(paths: &[PathBuf]) -> Vec<String> {
    paths.iter().map(|path| path.display().to_string()).collect()
}

fn print_list(title: &str, lines: &[String]) -> Result<()> {
    if !lines.is_empty() {
        say!("{title}:");
        for line in lines {
            // one name must not look like two
            say!("  {}", printable(line));
        }
    }
    Ok(())
}
