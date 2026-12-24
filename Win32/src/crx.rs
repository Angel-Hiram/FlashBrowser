//! Decode signed CRX containers. Only a developer proof with the declared
//! extension ID is accepted. A store countersignature alone isn't sufficient.
use anyhow::{bail, ensure, Context, Result};
use prost::Message;
use ring::signature::{self, VerificationAlgorithm};
use sha2::{Digest, Sha256};
use spki::{der::Decode, SubjectPublicKeyInfoRef};

#[derive(Message)]
struct Header {
    #[prost(message, repeated, tag = "2")]
    rsa: Vec<Proof>,
    #[prost(message, repeated, tag = "3")]
    ec: Vec<Proof>,
    #[prost(bytes, tag = "10000")]
    signed: Vec<u8>,
}
#[derive(Message)]
struct Proof {
    #[prost(bytes, tag = "1")]
    key: Vec<u8>,
    #[prost(bytes, tag = "2")]
    sig: Vec<u8>,
}
#[derive(Message)]
struct Signed {
    #[prost(bytes, tag = "1")]
    id: Vec<u8>,
}

fn field<'a>(input: &mut &'a [u8], size: usize) -> Result<&'a [u8]> {
    let (part, rest) = input.split_at_checked(size).context("Truncated CRX")?;
    *input = rest;
    Ok(part)
}
fn number(input: &mut &[u8]) -> Result<u32> {
    Ok(u32::from_le_bytes(field(input, 4)?.try_into()?))
}
fn verify(
    key: &[u8],
    sig: &[u8],
    data: &[u8],
    alg: &'static dyn VerificationAlgorithm,
    ec: bool,
) -> Result<()> {
    let spki =
        SubjectPublicKeyInfoRef::from_der(key).map_err(|_| anyhow::anyhow!("Invalid CRX key"))?;
    if ec {
        ensure!(
            spki.algorithm.oid.to_string() == "1.2.840.10045.2.1"
                && spki
                    .algorithm
                    .parameters_oid()
                    .ok()
                    .is_some_and(|v| v.to_string() == "1.2.840.10045.3.1.7"),
            "Expected P-256 key"
        );
    } else {
        ensure!(
            spki.algorithm.oid.to_string() == "1.2.840.113549.1.1.1",
            "Expected RSA key"
        );
    }
    let bits = spki
        .subject_public_key
        .as_bytes()
        .context("Invalid public key")?;
    signature::UnparsedPublicKey::new(alg, bits)
        .verify(data, sig)
        .map_err(|_| anyhow::anyhow!("CRX signature verification failed"))
}
pub fn unpack(mut input: &[u8]) -> Result<(Vec<u8>, &[u8])> {
    ensure!(field(&mut input, 4)? == b"Cr24", "Not a CRX file");
    let version = number(&mut input)?;
    let size = number(&mut input)? as usize;
    ensure!(size <= 1024 * 1024, "Oversized CRX header");
    let key = match version {
        2 => {
            let len = number(&mut input)? as usize;
            let key = field(&mut input, size)?;
            let sig = field(&mut input, len)?;
            verify(
                key,
                sig,
                input,
                &signature::RSA_PKCS1_1024_8192_SHA1_FOR_LEGACY_USE_ONLY,
                false,
            )?;
            key.to_vec()
        }
        3 => {
            let header = Header::decode(field(&mut input, size)?)?;
            let id = Signed::decode(header.signed.as_slice())?.id;
            ensure!(id.len() == 16, "Invalid CRX ID");
            let mut data = Vec::with_capacity(20 + header.signed.len() + input.len());
            data.extend_from_slice(b"CRX3 SignedData\0");
            data.extend_from_slice(&(header.signed.len() as u32).to_le_bytes());
            data.extend_from_slice(&header.signed);
            data.extend_from_slice(input);
            let (proof, ec) = header
                .rsa
                .into_iter()
                .map(|p| (p, false))
                .chain(header.ec.into_iter().map(|p| (p, true)))
                .find(|(p, _)| Sha256::digest(&p.key)[..16] == id[..])
                .context("No developer signature matching CRX ID")?;
            let alg: &'static dyn VerificationAlgorithm = if ec {
                &signature::ECDSA_P256_SHA256_ASN1
            } else {
                &signature::RSA_PKCS1_1024_8192_SHA256_FOR_LEGACY_USE_ONLY
            };
            verify(&proof.key, &proof.sig, &data, alg, ec)?;
            proof.key
        }
        _ => bail!("Unsupported CRX version {version}"),
    };
    ensure!(input.starts_with(b"PK\x03\x04"), "Missing ZIP content");
    Ok((key, input))
}
