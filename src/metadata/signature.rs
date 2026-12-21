//! Reads who signed an executable. The signature is NOT verified: it is a hint about the vendor.
use super::non_empty;
use x509_parser::der_parser::ber::BerObjectContent;
use x509_parser::der_parser::der::parse_der;
use x509_parser::prelude::*;

/// Common name of the code-signing certificate inside a PKCS#7 `SignedData`.
pub fn signer(pkcs7: &[u8]) -> Option<String> {
    let mut rest = certificates(pkcs7)?;
    while let Ok((next, certificate)) = X509Certificate::from_der(rest) {
        rest = next;
        let signs_code = matches!(
            certificate.extended_key_usage(),
            Ok(Some(usage)) if usage.value.code_signing
        );
        if signs_code && !certificate.is_ca() {
            let subject = certificate.subject();
            return subject
                .iter_organization()
                .chain(subject.iter_common_name())
                .find_map(|value| value.as_str().ok().and_then(non_empty));
        }
    }
    None
}

/// ContentInfo { oid, [0] SignedData { version, digests, content, [0] certificates, … } }
fn certificates(pkcs7: &[u8]) -> Option<&[u8]> {
    let (_, content_info) = parse_der(pkcs7).ok()?;
    let explicit = content_info.as_sequence().ok()?.get(1)?;
    let BerObjectContent::Unknown(wrapped) = &explicit.content else { return None };
    let (_, signed_data) = parse_der(wrapped.data).ok()?;
    signed_data.as_sequence().ok()?.iter().find_map(|field| match &field.content {
        BerObjectContent::Unknown(any) if any.tag().0 == 0 => Some(any.data),
        _ => None,
    })
}
