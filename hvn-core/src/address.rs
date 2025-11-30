use std::fmt;
use std::str::FromStr;

use bech32::{self, FromBase32, ToBase32, Variant};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Raw 32-byte HVN address (for v0.1.0 this can just be a random 32-byte key hash).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Address {
    bytes: [u8; 32],
}

impl Address {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Address { bytes }
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        self.bytes
    }

    /// Encode this address as a `hvn1…` bech32 string.
    pub fn to_bech32(&self) -> Result<String, AddressError> {
        // bech32 0.9.1 takes &str as HRP, no Hrp type
        let s = bech32::encode("hvn", self.bytes.to_base32(), Variant::Bech32)
            .map_err(AddressError::Bech32Error)?;
        Ok(s)
    }

    /// Parse a `hvn1…` string into an Address.
    pub fn from_bech32(s: &str) -> Result<Self, AddressError> {
        let (hrp, data, variant) = bech32::decode(s).map_err(AddressError::Bech32Error)?;

        if hrp != "hvn" {
            return Err(AddressError::InvalidHrp(hrp));
        }

        if variant != Variant::Bech32 {
            return Err(AddressError::InvalidVariant);
        }

        let bytes: Vec<u8> = Vec::<u8>::from_base32(&data)
            .map_err(AddressError::Bech32Error)?;

        if bytes.len() != 32 {
            return Err(AddressError::InvalidLength(bytes.len()));
        }

        let mut arr = [0u8; 32];
        arr.copy_from_slice(&bytes);
        Ok(Address { bytes: arr })
    }
}

/// Errors that can occur while parsing / encoding addresses.
#[derive(Debug)]
pub enum AddressError {
    InvalidHrp(String),
    InvalidVariant,
    InvalidLength(usize),
    Bech32Error(bech32::Error),
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddressError::InvalidHrp(hrp) => write!(f, "invalid HRP for HVN address: {}", hrp),
            AddressError::InvalidVariant => write!(f, "invalid bech32 variant for HVN address"),
            AddressError::InvalidLength(len) => {
                write!(f, "invalid HVN address length: expected 32 bytes, got {}", len)
            }
            AddressError::Bech32Error(e) => write!(f, "bech32 error: {}", e),
        }
    }
}

impl std::error::Error for AddressError {}

impl FromStr for Address {
    type Err = AddressError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Address::from_bech32(s)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to_bech32() {
            Ok(s) => write!(f, "{}", s),
            Err(_) => write!(f, "<invalid-hvn-address>"),
        }
    }
}

/// Serialize as a `hvn1…` string.
impl Serialize for Address {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = self
            .to_bech32()
            .map_err(|e| serde::ser::Error::custom(e.to_string()))?;
        serializer.serialize_str(&s)
    }
}

/// Deserialize from a `hvn1…` string.
impl<'de> Deserialize<'de> for Address {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Address::from_str(&s).map_err(serde::de::Error::custom)
    }
}
