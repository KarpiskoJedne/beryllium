//! AES-128/CFB8 stream encryption for Minecraft connections.
//!
//! Minecraft uses CFB with an 8-bit feedback segment. The initial 16-byte
//! shift register (IV) is the shared AES-128 key, and an independent cipher
//! state is maintained for each direction. Both encryption and decryption
//! compute `AES128_encrypt(shift_register)` per byte and shift in the
//! ciphertext byte.

use aes::Aes128;
use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};

/// AES-128 key/IV length in bytes.
pub const CIPHER_KEY_LEN: usize = 16;

/// Stateful AES-128/CFB8 stream transform (one direction).
#[derive(Clone)]
pub struct Cfb8 {
    cipher: Aes128,
    shift: [u8; CIPHER_KEY_LEN],
}

impl std::fmt::Debug for Cfb8 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cfb8 { .. }")
    }
}

impl Cfb8 {
    /// Create a CFB8 state with explicit key and IV (both 16 bytes).
    pub fn new(key: &[u8; CIPHER_KEY_LEN], iv: &[u8; CIPHER_KEY_LEN]) -> Self {
        let key_block = Array::from(*key);
        Self {
            cipher: Aes128::new(&key_block),
            shift: *iv,
        }
    }

    /// Create a Minecraft CFB8 state where IV = key.
    pub fn with_key(key: &[u8; CIPHER_KEY_LEN]) -> Self {
        Self::new(key, key)
    }

    #[inline]
    fn keystream_byte(&self) -> u8 {
        let mut block = Array::from(self.shift);
        self.cipher.encrypt_block(&mut block);
        block[0]
    }

    #[inline]
    fn advance(&mut self, feedback: u8) {
        self.shift.copy_within(1..CIPHER_KEY_LEN, 0);
        self.shift[CIPHER_KEY_LEN - 1] = feedback;
    }

    /// Encrypt bytes in place, preserving stream state across calls.
    pub fn encrypt(&mut self, data: &mut [u8]) {
        for byte in data {
            let ciphertext = *byte ^ self.keystream_byte();
            self.advance(ciphertext);
            *byte = ciphertext;
        }
    }

    /// Decrypt bytes in place, preserving stream state across calls.
    pub fn decrypt(&mut self, data: &mut [u8]) {
        for byte in data {
            let ciphertext = *byte;
            let plaintext = ciphertext ^ self.keystream_byte();
            self.advance(ciphertext);
            *byte = plaintext;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NIST_KEY: [u8; 16] = [
        0x2b, 0x7e, 0x15, 0x16, 0x28, 0xae, 0xd2, 0xa6, 0xab, 0xf7, 0x15, 0x88, 0x09, 0xcf, 0x4f,
        0x3c,
    ];
    const NIST_IV: [u8; 16] = [
        0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e,
        0x0f,
    ];
    const NIST_PLAINTEXT: [u8; 16] = [
        0x6b, 0xc1, 0xbe, 0xe2, 0x2e, 0x40, 0x9f, 0x96, 0xe9, 0x3d, 0x7e, 0x11, 0x73, 0x93, 0x17,
        0x2a,
    ];
    const NIST_CIPHERTEXT: [u8; 16] = [
        0x3b, 0x79, 0x42, 0x4c, 0x9c, 0x0d, 0xd4, 0x36, 0xba, 0xce, 0x9e, 0x0e, 0xd4, 0x58, 0x6a,
        0x4f,
    ];

    #[test]
    fn nist_aes128_cfb8_vector() {
        let mut data = NIST_PLAINTEXT;
        Cfb8::new(&NIST_KEY, &NIST_IV).encrypt(&mut data);
        assert_eq!(data, NIST_CIPHERTEXT);

        Cfb8::new(&NIST_KEY, &NIST_IV).decrypt(&mut data);
        assert_eq!(data, NIST_PLAINTEXT);
    }

    #[test]
    fn stream_state_is_preserved_across_chunks() {
        let key = [0x42; 16];
        let message: Vec<u8> = (0..=255).cycle().take(1024).collect();

        let mut whole = message.clone();
        Cfb8::with_key(&key).encrypt(&mut whole);

        let mut split = message.clone();
        {
            let mut encryptor = Cfb8::with_key(&key);
            encryptor.encrypt(&mut split[..7]);
            encryptor.encrypt(&mut split[7..200]);
            encryptor.encrypt(&mut split[200..]);
        }
        assert_eq!(split, whole);

        let mut decryptor = Cfb8::with_key(&key);
        for (index, byte) in split.iter_mut().enumerate() {
            decryptor.decrypt(std::slice::from_mut(byte));
            assert_eq!(*byte, message[index]);
        }
    }
}
