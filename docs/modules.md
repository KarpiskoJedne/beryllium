# Beryllium Module Reference

Every block, mob, and system mechanic in Beryllium is implemented as an independently toggleable module. 

## Architectural Guarantees

1. **Zero Cost When Disabled**: Disabled modules are never instantiated, allocate zero memory, and incur zero CPU overhead in the tick loop.
2. **Modular Isolation**: Modules communicate via region-sharded message passing and ECS components. There are no global locks or circular dependencies.
3. **Dynamic Toggle**: Modules can be enabled or disabled per world/region tier.

---

## Block Modules (73 Modules)

All block modules default to `disabled` (`enabled = false`). When disabled, blocks occupy no additional memory beyond static ID mappings.

| Module Identifier | Struct Name | Default State | Description |
|---|---|---|---|
| `block_stone` | `BlockStoneModule` | Disabled | Standard stone block |
| `block_stone_bricks` | `BlockStoneBricksModule` | Disabled | Stone bricks |
| `block_stone_slab` | `BlockStoneSlabModule` | Disabled | Stone slab |
| `block_stone_wall` | `BlockStoneWallModule` | Disabled | Stone wall |
| `block_stone_stairs` | `BlockStoneStairsModule` | Disabled | Stone stairs |
| `block_dirt` | `BlockDirtModule` | Disabled | Dirt block |
| `block_grass_block` | `BlockGrassBlockModule` | Disabled | Grass block |
| `block_sand` | `BlockSandModule` | Disabled | Sand block |
| `block_gravel` | `BlockGravelModule` | Disabled | Gravel block |
| `block_coal_ore` | `BlockCoalOreModule` | Disabled | Coal ore |
| `block_iron_ore` | `BlockIronOreModule` | Disabled | Iron ore |
| `block_gold_ore` | `BlockGoldOreModule` | Disabled | Gold ore |
| `block_diamond_ore` | `BlockDiamondOreModule` | Disabled | Diamond ore |
| `block_redstone_ore` | `BlockRedstoneOreModule` | Disabled | Redstone ore |
| `block_lapis_ore` | `BlockLapisOreModule` | Disabled | Lapis lazuli ore |
| `block_emerald_ore` | `BlockEmeraldOreModule` | Disabled | Emerald ore |
| `block_nether_quartz_ore` | `BlockNetherQuartzOreModule` | Disabled | Nether quartz ore |
| `block_oak_log` | `BlockOakLogModule` | Disabled | Oak log |
| `block_oak_planks` | `BlockOakPlanksModule` | Disabled | Oak planks |
| `block_oak_leaves` | `BlockOakLeavesModule` | Disabled | Oak leaves |
| `block_oak_stairs` | `BlockOakStairsModule` | Disabled | Oak stairs |
| `block_oak_fence` | `BlockOakFenceModule` | Disabled | Oak fence |
| `block_chest` | `BlockChestModule` | Disabled | Chest inventory container |
| `block_furnace` | `BlockFurnaceModule` | Disabled | Smelting furnace container |
| `block_crafting_table` | `BlockCraftingTableModule` | Disabled | Crafting interface |
| `block_enchanting_table` | `BlockEnchantingTableModule` | Disabled | Enchanting table |
| `block_anvil` | `BlockAnvilModule` | Disabled | Item repair anvil |
| `block_beacon` | `BlockBeaconModule` | Disabled | Status effect beacon |
| `block_hopper` | `BlockHopperModule` | Disabled | Item transfer hopper |
| `block_dispenser` | `BlockDispenserModule` | Disabled | Dispenser container |
| `block_dropper` | `BlockDropperModule` | Disabled | Dropper container |
| `block_observer` | `BlockObserverModule` | Disabled | Redstone state observer |
| `block_piston` | `BlockPistonModule` | Disabled | Piston pushing logic |
| `block_sticky_piston` | `BlockStickyPistonModule` | Disabled | Sticky piston pulling logic |
| `block_redstone_wire` | `BlockRedstoneWireModule` | Disabled | Redstone signal propagation |
| `block_repeater` | `BlockRepeaterModule` | Disabled | Redstone repeater |
| `block_comparator` | `BlockComparatorModule` | Disabled | Redstone comparator |
| `block_water` | `BlockWaterModule` | Disabled | Flowing water fluid dynamics |
| `block_lava` | `BlockLavaModule` | Disabled | Flowing lava fluid dynamics |
| `block_obsidian` | `BlockObsidianModule` | Disabled | Obsidian block |
| `block_bedrock` | `BlockBedrockModule` | Disabled | Unbreakable bedrock |
| `block_glass` | `BlockGlassModule` | Disabled | Translucent glass |
| `block_ice` | `BlockIceModule` | Disabled | Slippery ice block |
| `block_snow` | `BlockSnowModule` | Disabled | Snow layer |
| `block_cactus` | `BlockCactusModule` | Disabled | Cactus hazard block |
| `block_sugar_cane` | `BlockSugarCaneModule` | Disabled | Sugar cane crop |
| `block_wheat` | `BlockWheatModule` | Disabled | Wheat crop growth |
| `block_carrot` | `BlockCarrotModule` | Disabled | Carrot crop growth |
| `block_potato` | `BlockPotatoModule` | Disabled | Potato crop growth |
| `block_nether_wart` | `BlockNetherWartModule` | Disabled | Nether wart crop |
| `block_portal` | `BlockPortalModule` | Disabled | Nether portal gateway |
| `block_end_portal` | `BlockEndPortalModule` | Disabled | End portal gateway |
| `block_magma` | `BlockMagmaModule` | Disabled | Magma block damage |
| `block_soul_sand` | `BlockSoulSandModule` | Disabled | Soul sand slow effect |
| `block_netherrack` | `BlockNetherrackModule` | Disabled | Netherrack block |
| `block_end_stone` | `BlockEndStoneModule` | Disabled | End stone block |
| `block_purpur` | `BlockPurpurModule` | Disabled | Purpur block |
| `block_shulker_box` | `BlockShulkerBoxModule` | Disabled | Shulker box container |
| `block_campfire` | `BlockCampfireModule` | Disabled | Campfire cooking / damage |
| `block_sculk` | `BlockSculkModule` | Disabled | Sculk vibration sensor |
| `block_sculk_catalyst` | `BlockSculkCatalystModule` | Disabled | Sculk spread catalyst |
| `block_sculk_shrieker` | `BlockSculkShriekerModule` | Disabled | Sculk shrieker warden summon |
| `block_mangrove_log` | `BlockMangroveLogModule` | Disabled | Mangrove log |
| `block_cherry_log` | `BlockCherryLogModule` | Disabled | Cherry log |
| `block_bamboo_block` | `BlockBambooBlockModule` | Disabled | Bamboo block |
| `block_mud` | `BlockMudModule` | Disabled | Mud block |
| `block_packed_mud` | `BlockPackedMudModule` | Disabled | Packed mud |
| `block_mud_bricks` | `BlockMudBricksModule` | Disabled | Mud bricks |
| `block_suspicious_sand` | `BlockSuspiciousSandModule` | Disabled | Archeology sand |
| `block_suspicious_gravel` | `BlockSuspiciousGravelModule` | Disabled | Archeology gravel |
| `block_chiseled_bookshelf` | `BlockChiseledBookshelfModule` | Disabled | Chiseled bookshelf container |
| `block_copper_block` | `BlockCopperBlockModule` | Disabled | Copper block |
| `block_lightning_rod` | `BlockLightningRodModule` | Disabled | Lightning rod |

---

## Mob Modules (56 Modules)

All mob modules default to `disabled`. When disabled, entity spawning and AI ticking for that mob type are completely inactive.

| Module Identifier | Struct Name | Default State | Description |
|---|---|---|---|
| `mob_zombie` | `MobZombieModule` | Disabled | Zombie AI, melee attack, burning in sunlight |
| `mob_creeper` | `MobCreeperModule` | Disabled | Creeper fuse, explosion mechanics |
| `mob_skeleton` | `MobSkeletonModule` | Disabled | Skeleton archer AI, ranged attacks |
| `mob_spider` | `MobSpiderModule` | Disabled | Spider wall-climbing and leap AI |
| `mob_pig` | `MobPigModule` | Disabled | Pig passive AI |
| `mob_cow` | `MobCowModule` | Disabled | Cow passive AI, milking |
| `mob_sheep` | `MobSheepModule` | Disabled | Sheep grazing and shearing |
| `mob_chicken` | `MobChickenModule` | Disabled | Chicken egg laying and movement |
| `mob_horse` | `MobHorseModule` | Disabled | Horse riding and jumping |
| `mob_wolf` | `MobWolfModule` | Disabled | Wolf taming and attack AI |
| `mob_cat` | `MobCatModule` | Disabled | Cat taming AI |
| `mob_villager` | `MobVillagerModule` | Disabled | Villager trading and profession AI |
| `mob_iron_golem` | `MobIronGolemModule` | Disabled | Iron Golem village defense |
| `mob_snow_golem` | `MobSnowGolemModule` | Disabled | Snow Golem snowball attack |
| `mob_ender_dragon` | `MobEnderDragonModule` | Disabled | Ender Dragon boss fight AI |
| `mob_wither` | `MobWitherModule` | Disabled | Wither boss spawn and attack AI |
| `mob_warden` | `MobWardenModule` | Disabled | Warden vibration tracking and sonic boom |
| `mob_piglin` | `MobPiglinModule` | Disabled | Piglin barter and aggression AI |
| `mob_hoglin` | `MobHoglinModule` | Disabled | Hoglin attack AI |
| `mob_strider` | `MobStriderModule` | Disabled | Strider lava walking AI |
| `mob_allay` | `MobAllayModule` | Disabled | Allay item collection AI |
| `mob_axolotl` | `MobAxolotlModule` | Disabled | Axolotl hunting and play dead AI |
| `mob_frog` | `MobFrogModule` | Disabled | Frog tongue grab AI |
| `mob_tadpole` | `MobTadpoleModule` | Disabled | Tadpole swimming AI |
| `mob_camel` | `MobCamelModule` | Disabled | Camel riding AI |
| `mob_sniffer` | `MobSnifferModule` | Disabled | Sniffer seed digging AI |
| `mob_bee` | `MobBeeModule` | Disabled | Bee pollination and hive return |
| `mob_phantom` | `MobPhantomModule` | Disabled | Phantom insomnia swoop attack |
| `mob_drowned` | `MobDrownedModule` | Disabled | Drowned aquatic combat AI |
| `mob_husk` | `MobHuskModule` | Disabled | Husk desert zombie AI |
| `mob_stray` | `MobStrayModule` | Disabled | Stray slowness arrow AI |
| `mob_vex` | `MobVexModule` | Disabled | Vex phasing flight AI |
| `mob_evoker` | `MobEvokerModule` | Disabled | Evoker spell casting AI |
| `mob_vindicator` | `MobVicatorModule` | Disabled | Vicator axe combat AI |
| `mob_pillager` | `MobPillagerModule` | Disabled | Pillager crossbow AI |
| `mob_ravager` | `MobRavagerModule` | Disabled | Ravager charge attack AI |
| `mob_witch` | `MobWitchModule` | Disabled | Witch potion throwing AI |
| `mob_slime` | `MobSlimeModule` | Disabled | Slime jump and split AI |
| `mob_magma_cube` | `MobMagmaCubeModule` | Disabled | Magma cube jump AI |
| `mob_ghast` | `MobGhastModule` | Disabled | Ghast fireball spitting AI |
| `mob_blaze` | `MobBlazeModule` | Disabled | Blaze fireball barrage AI |
| `mob_magma` | `MobMagmaModule` | Disabled | Magma entity |
| `mob_enderman` | `MobEndermanModule` | Disabled | Enderman teleportation and gaze AI |
| `mob_endermite` | `MobEndermiteModule` | Disabled | Endermite parasite AI |
| `mob_shulker` | `MobShulkerModule` | Disabled | Shulker projectile attack AI |
| `mob_silverfish` | `MobSilverfishModule` | Disabled | Silverfish infest stone AI |
| `mob_guardian` | `MobGuardianModule` | Disabled | Guardian laser beam AI |
| `mob_elder_guardian` | `MobElderGuardianModule` | Disabled | Elder Guardian mining fatigue AI |
| `mob_phantom` | `MobPhantomModule` | Disabled | Phantom swoop AI |
| `mob_zombified_piglin` | `MobZombifiedPiglinModule` | Disabled | Zombified piglin neutral AI |
| `mob_glow_squid` | `MobGlowSquidModule` | Disabled | Glow squid floating AI |
| `mob_squid` | `MobSquidModule` | Disabled | Squid swimming AI |
| `mob_turtle` | `MobTurtleModule` | Disabled | Turtle egg laying AI |
| `mob_dolphin` | `MobDolphinModule` | Disabled | Dolphin pod escort AI |
| `mob_panda` | `MobPandaModule` | Disabled | Panda sneeze and roll AI |
| `mob_fox` | `MobFoxModule` | Disabled | Fox sleeping and hunting AI |

---

## System Modules (23 Modules)

System modules govern core simulation and network services.

| Module Identifier | Struct Name | Default State | Description |
|---|---|---|---|
| `system_physics` | `SystemPhysicsModule` | Disabled | Gravity, velocity integration, and AABB collision resolution |
| `system_block_break` | `SystemBlockBreakModule` | Disabled | Block mining progress, drops, and tools |
| `system_block_place` | `SystemBlockPlaceModule` | Disabled | Raycasting and block placement validation |
| `system_chat` | `SystemChatModule` | Disabled | Player chat routing and formatting |
| `system_commands` | `SystemCommandsModule` | Disabled | Server command parser (`/op`, `/tp`, `/kick`, `/ban`) |
| `system_death` | `SystemDeathModule` | Disabled | Damage calculation, respawn, and item drops |
| `system_gamemode` | `SystemGamemodeModule` | Disabled | Survival, Creative, Adventure, Spectator mode rules |
| `system_difficulty` | `SystemDifficultyModule` | Disabled | Peaceful, Easy, Normal, Hard scaling |
| `system_lighting` | `SystemLightingModule` | Disabled | Sky and block light propagation calculations |
| `system_time` | `SystemTimeModule` | Disabled | Day/night cycle progression ticks |
| `system_weather` | `SystemWeatherModule` | Disabled | Rain, snow, and thunder state progression |
| `system_combat` | `SystemCombatModule` | Disabled | Attack cooldowns, sweep attacks, knockback |
| `system_inventory` | `SystemInventoryModule` | Disabled | Container inventory syncing and dragging |
| `system_crafting` | `SystemCraftingModule` | Disabled | Recipe matching and crafting output |
| `system_enchanting` | `SystemEnchantingModule` | Disabled | Experience cost and enchantment selection |
| `system_portal` | `SystemPortalModule` | Disabled | Dimension travel transition logic |
| `system_scoreboard` | `SystemScoreboardModule` | Disabled | Sidebar score display and teams |
| `system_bossbar` | `SystemBossbarModule` | Disabled | Boss health bar synchronization |
| `system_advancement` | `SystemAdvancementModule` | Disabled | Advancement criteria tracking and toasts |
| `system_statistic` | `SystemStatisticModule` | Disabled | Player stats persistence and packets |
| `system_spectator` | `SystemSpectatorModule` | Disabled | Spectator entity following mode |
| `system_teleport` | `SystemTeleportModule` | Disabled | Safe cross-dimension and cross-region teleportation |
| `system_tick_spreading` | `SystemTickSpreadingModule` | Disabled | Staggers entity AI and block ticks across multiple ticks to prevent spikes |

---

## Resource Cost Summary

- **Disabled Modules**: 0 bytes RAM, 0 CPU cycles. Omitting unused modules significantly reduces memory footprint and cache contention.
- **Enabled Block Modules**: ~48 bytes per block type definition, plus active chunk state only when blocks are placed.
- **Enabled Mob Modules**: ~96 bytes per mob type definition, plus entity component allocations only when spawned in active regions.
- **Enabled System Modules**: CPU cost scales linearly with active entities and chunks in regions using lock-free message passing.
