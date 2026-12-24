use super::digest;

#[test]
fn fingerprints_are_lowercase_sha256_hex_of_the_content() {
    assert_eq!(
        digest(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
