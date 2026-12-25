# Developer Documentation

## Creating New Modules

### Block Module

Create `crates/server/src/modules/block_myblock.rs`:

```rust
//! My block module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct BlockMyBlockModule {
    pub enabled: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for BlockMyBlockModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for BlockMyBlockModule {
    fn id(&self) -> &'static str {
        "block_myblock"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "block_myblock", "My block module initialized");
    }
}
```

Register in `crates/server/src/modules/mod.rs`:
```rust
pub mod block_myblock;
pub use block_myblock::BlockMyBlockModule;
```

### Mob Module

Create `crates/server/src/modules/mob_mymob.rs`:

```rust
//! My mob module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct MobMyMobModule {
    pub enabled: bool,
    pub health: f64,
    pub damage: f64,
}

#[allow(clippy::derivable_impls)]
impl Default for MobMyMobModule {
    fn default() -> Self {
        Self {
            enabled: false,
            health: 20.0,
            damage: 2.0,
        }
    }
}

impl Module for MobMyMobModule {
    fn id(&self) -> &'static str {
        "mob_mymob"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "mob_mymob", "My mob module initialized");
    }
}
```

### System Module

Create `crates/server/src/modules/system_mysystem.rs`:

```rust
//! My system module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct SystemMySystemModule {
    pub enabled: bool,
}

#[allow(clippy::derivable_impls)]
impl Default for SystemMySystemModule {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for SystemMySystemModule {
    fn id(&self) -> &'static str {
        "system_mysystem"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "system_mysystem", "My system module initialized");
    }

    fn on_tick(&mut self, _region: &beryllium_core::Region, _dt: f64) {
        if self.enabled {
            // Per-tick logic here
        }
    }
}
```

## Protocol Translation

Add a new protocol version translator in `crates/protocol/src/translator/`:

1. Create `vXXXX.rs` implementing `ProtocolTranslator`
2. Register it in `crates/protocol/src/translator/mod.rs` via `register_all()`
3. Add the version to `crates/protocol/src/version_registry.rs`

## Build & Test

```bash
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
