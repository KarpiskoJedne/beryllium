# Module Documentation

Every block, mob, and mechanic is its own independently toggleable module.
Disabled modules cost zero CPU/RAM at runtime — they are never instantiated
and never tick.

## Block Modules (73 modules)

Each block type is a separate module. All default to disabled.

| Module | ID | Default | Description |
|--------|----|---------|-------------|
| `BlockStoneModule` | `block_stone` | disabled | Stone block |
| `BlockStoneBricksModule` | `block_stone_bricks` | disabled | Stone bricks |
| `BlockStoneSlabModule` | `block_stone_slab` | disabled | Stone slab |
| `BlockStoneWallModule` | `block_stone_wall` | disabled | Stone wall |
| `BlockStoneStairsModule` | `block_stone_stairs` | disabled | Stone stairs |
| `BlockDirtModule` | `block_dirt` | disabled | Dirt block |
| `BlockGrassBlockModule` | `block_grass_block` | disabled | Grass block |
| `BlockSandModule` | `block_sand` | disabled | Sand block |
| `BlockCoalOreModule` | `block_coal_ore` | disabled | Coal ore |
| `BlockIronOreModule` | `block_iron_ore` | disabled | Iron ore |
| `BlockGoldOreModule` | `block_gold_ore` | disabled | Gold ore |
| `BlockDiamondOreModule` | `block_diamond_ore` | disabled | Diamond ore |
| `BlockPistonModule` | `block_piston` | disabled | Piston |
| `BlockChestModule` | `block_chest` | disabled | Chest |
| ... | ... | ... | ... |

## Mob Modules (56 modules)

| Module | ID | Default | Description |
|--------|----|---------|-------------|
| `MobZombieModule` | `mob_zombie` | disabled | Zombie |
| `MobCreeperModule` | `mob_creeper` | disabled | Creeper |
| `MobSkeletonModule` | `mob_skeleton` | disabled | Skeleton |
| `MobSpiderModule` | `mob_spider` | disabled | Spider |
| `MobPigModule` | `mob_pig` | disabled | Pig |
| `MobCowModule` | `mob_cow` | disabled | Cow |
| `MobWitherModule` | `mob_wither` | disabled | Wither boss |
| `MobWardenModule` | `mob_warden` | disabled | Warden boss |
| ... | ... | ... | ... |

## System Modules (23 modules)

| Module | ID | Default | Description |
|--------|----|---------|-------------|
| `SystemPhysicsModule` | `system_physics` | disabled | Gravity, velocity, collision |
| `SystemBlockBreakModule` | `system_block_break` | disabled | Block breaking, drops |
| `SystemBlockPlaceModule` | `system_block_place` | disabled | Block placement |
| `SystemChatModule` | `system_chat` | disabled | Player chat |
| `SystemCommandsModule` | `system_commands` | disabled | /op, /kick, /ban, /tp, etc. |
| `SystemDeathModule` | `system_death` | disabled | Death, damage |
| `SystemGamemodeModule` | `system_gamemode` | disabled | Survival/Creative/Adv/Spec |
| `SystemDifficultyModule` | `system_difficulty` | disabled | Peaceful/Hard, etc. |
| `SystemLightingModule` | `system_lighting` | disabled | Light propagation |
| `SystemTimeModule` | `system_time` | disabled | Day/night cycle |
| `SystemWeatherModule` | `system_weather` | disabled | Rain, thunderstorms |
| ... | ... | ... | ... |

## Resource Cost

- **Disabled modules**: 0 bytes RAM, 0 CPU cycles
- **Enabled modules**: Minimal struct overhead (~50 bytes) + per-tick logic cost
- **Blocks**: No per-block state when disabled; enabled blocks track placement/breaking
- **Mobs**: No entity AI when disabled; enabled mobs tick and pathfind
