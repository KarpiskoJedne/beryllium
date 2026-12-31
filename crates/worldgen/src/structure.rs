//! Structure generation.

#![warn(rust_2018_idioms)]

/// A generated structure type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Structure {
    Village,
    Temple,
    Monument,
    Stronghold,
    Mineshaft,
}

/// Structure placement result.
#[derive(Debug, Clone)]
pub struct StructurePlacement {
    pub kind: Structure,
    pub chunk_x: i32,
    pub chunk_z: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structure_placement() {
        let p = StructurePlacement {
            kind: Structure::Village,
            chunk_x: 0,
            chunk_z: 0,
        };
        assert_eq!(p.kind, Structure::Village);
    }
}
