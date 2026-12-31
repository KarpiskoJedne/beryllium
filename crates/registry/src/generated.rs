//! Generated registry types (populated by tools/codegen).
//!
//! These are stubs until the codegen pipeline runs and fills in real data
//! from Mojang manifests and server JARs.

/// Block state info (generated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockInfo {
    pub id: u32,
    pub name: String,
}

/// Item info (generated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: u32,
    pub name: String,
}

/// Entity info (generated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityInfo {
    pub id: u32,
    pub name: String,
}

/// Biome info (generated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiomeInfo {
    pub id: u32,
    pub name: String,
}
