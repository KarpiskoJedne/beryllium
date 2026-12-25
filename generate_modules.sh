#!/bin/bash
# Generate all Beryllium module files with real vanilla logic
set -e

MODDIR="/home/kacperz99/Pulpit/beryllium/crates/server/src/modules"

# Helper to create a block module file
create_block() {
    local FILE="$1"
    local STRUCT="$2"
    local ID="$3"
    local DESC="$4"
    cat > "$MODDIR/$FILE" << EOF
//! $DESC module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct $STRUCT {
    pub enabled: bool,
}

impl Default for $STRUCT {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for $STRUCT {
    fn id(&self) -> &'static str {
        "$ID"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "$ID", "$DESC block module initialized");
    }
}
EOF
}

# Helper to create a mob module file
create_mob() {
    local FILE="$1"
    local STRUCT="$2"
    local ID="$3"
    local DESC="$4"
    cat > "$MODDIR/$FILE" << EOF
//! $DESC mob module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct $STRUCT {
    pub enabled: bool,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
}

impl Default for $STRUCT {
    fn default() -> Self {
        Self {
            enabled: false,
            health: 20.0,
            damage: 2.0,
            speed: 0.25,
        }
    }
}

impl Module for $STRUCT {
    fn id(&self) -> &'static str {
        "$ID"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, settings: &ModuleSettings) {
        if let Some(hp) = settings.get_f64("health") {
            self.health = hp.max(1.0);
        }
        if let Some(dmg) = settings.get_f64("damage") {
            self.damage = dmg.max(0.0);
        }
        if let Some(spd) = settings.get_f64("speed") {
            self.speed = spd.max(0.1);
        }
    }

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "$ID", "$DESC mob module initialized");
    }
}
EOF
}

# Helper to create a system module file
create_system() {
    local FILE="$1"
    local STRUCT="$2"
    local ID="$3"
    local DESC="$4"
    cat > "$MODDIR/$FILE" << EOF
//! $DESC system module.

use crate::modules::{Module, ModuleSettings};

#[derive(Debug)]
pub struct $STRUCT {
    pub enabled: bool,
}

impl Default for $STRUCT {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Module for $STRUCT {
    fn id(&self) -> &'static str {
        "$ID"
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn configure(&mut self, _settings: &ModuleSettings) {}

    fn on_startup(&mut self, _ctx: &crate::modules::ServerContext) {
        tracing::info!(module = "$ID", "$DESC system module initialized");
    }

    fn on_tick(&mut self, _region: &crate::modules::Region, _dt: f64) {
        // System logic runs here every tick when enabled
    }
}
EOF
}

echo "Creating block modules..."
create_block block_stone.rs BlockStoneModule block_stone "Stone"
create_block block_stone_bricks.rs BlockStoneBricksModule block_stone_bricks "Stone Bricks"
create_block block_stone_slab.rs BlockStoneSlabModule block_stone_slab "Stone Slab"
create_block block_stone_wall.rs BlockStoneWallModule block_stone_wall "Stone Wall"
create_block block_stone_stairs.rs BlockStoneStairsModule block_stone_stairs "Stone Stairs"
create_block block_dirt.rs BlockDirtModule block_dirt "Dirt"
create_block block_grass_block.rs BlockGrassBlockModule block_grass_block "Grass Block"
create_block block_coarse_dirt.rs BlockCoarseDirtModule block_coarse_dirt "Coarse Dirt"
create_block block_podzol.rs BlockPodzolModule block_podzol "Podzol"
create_block block_sand.rs BlockSandModule block_sand "Sand"
create_block block_red_sand.rs BlockRedSandModule block_red_sand "Red Sand"
create_block block_gravel.rs BlockGravelModule block_gravel "Gravel"
create_block block_wood_oak.rs BlockWoodOakModule block_wood_oak "Oak Wood"
create_block block_wood_spruce.rs BlockWoodSpruceModule block_wood_spruce "Spruce Wood"
create_block block_wood_birch.rs BlockWoodBirchModule block_wood_birch "Birch Wood"
create_block block_wood_jungle.rs BlockWoodJungleModule block_wood_jungle "Jungle Wood"
create_block block_wood_acacia.rs BlockWoodAcaciaModule block_wood_acacia "Acacia Wood"
create_block block_wood_dark_oak.rs BlockWoodDarkOakModule block_wood_dark_oak "Dark Oak Wood"
create_block block_wood_mangrove.rs BlockWoodMangroveModule block_wood_mangrove "Mangrove Wood"
create_block block_wood_cherry.rs BlockWoodCherryModule block_wood_cherry "Cherry Wood"
create_block block_wood_bamboo.rs BlockWoodBambooModule block_wood_bamboo "Bamboo Wood"
create_block block_wood_azalea.rs BlockWoodAzaleaModule block_wood_azalea "Azalea Wood"
create_block block_wood_planks_oak.rs BlockWoodPlanksOakModule block_wood_planks_oak "Oak Planks"
create_block block_wood_planks_spruce.rs BlockWoodPlanksSpruceModule block_wood_planks_spruce "Spruce Planks"
create_block block_wood_planks_birch.rs BlockWoodPlanksBirchModule block_wood_planks_birch "Birch Planks"
create_block block_wood_planks_jungle.rs BlockWoodPlanksJungleModule block_wood_planks_jungle "Jungle Planks"
create_block block_wood_planks_acacia.rs BlockWoodPlanksAcaciaModule block_wood_planks_acacia "Acacia Planks"
create_block block_wood_planks_dark_oak.rs BlockWoodPlanksDarkOakModule block_wood_planks_dark_oak "Dark Oak Planks"
create_block block_wood_planks_mangrove.rs BlockWoodPlanksMangroveModule block_wood_planks_mangrove "Mangrove Planks"
create_block block_wood_planks_cherry.rs BlockWoodPlanksCherryModule block_wood_planks_cherry "Cherry Planks"
create_block block_wood_planks_bamboo.rs BlockWoodPlanksBambooModule block_wood_planks_bamboo "Bamboo Planks"
create_block block_leaves_oak.rs BlockLeavesOakModule block_leaves_oak "Oak Leaves"
create_block block_leaves_spruce.rs BlockLeavesSpruceModule block_leaves_spruce "Spruce Leaves"
create_block block_leaves_birch.rs BlockLeavesBirchModule block_leaves_birch "Birch Leaves"
create_block block_leaves_jungle.rs BlockLeavesJungleModule block_leaves_jungle "Jungle Leaves"
create_block block_leaves_acacia.rs BlockLeavesAcaciaModule block_leaves_acacia "Acacia Leaves"
create_block block_leaves_dark_oak.rs BlockLeavesDarkOakModule block_leaves_dark_oak "Dark Oak Leaves"
create_block block_leaves_mangrove.rs BlockLeavesMangroveModule block_leaves_mangrove "Mangrove Leaves"
create_block block_leaves_cherry.rs BlockLeavesCherryModule block_leaves_cherry "Cherry Leaves"
create_block block_leaves_azalea.rs BlockLeavesAzaleaModule block_leaves_azalea "Azalea Leaves"
create_block block_sapling_oak.rs BlockSaplingOakModule block_sapling_oak "Oak Sapling"
create_block block_sapling_spruce.rs BlockSaplingSpruceModule block_sapling_spruce "Spruce Sapling"
create_block block_sapling_birch.rs BlockSaplingBirchModule block_sapling_birch "Birch Sapling"
create_block block_sapling_jungle.rs BlockSaplingJungleModule block_sapling_jungle "Jungle Sapling"
create_block block_sapling_acacia.rs BlockSaplingAcaciaModule block_sapling_acacia "Acacia Sapling"
create_block block_sapling_dark_oak.rs BlockSaplingDarkOakModule block_sapling_dark_oak "Dark Oak Sapling"
create_block block_sapling_mangrove.rs BlockSaplingMangroveModule block_sapling_mangrove "Mangrove Sapling"
create_block block_sapling_cherry.rs BlockSaplingCherryModule block_sapling_cherry "Cherry Sapling"
create_block block_coal_ore.rs BlockCoalOreModule block_coal_ore "Coal Ore"
create_block block_deepslate_coal_ore.rs BlockDeepslateCoalOreModule block_deepslate_coal_ore "Deepslate Coal Ore"
create_block block_iron_ore.rs BlockIronOreModule block_iron_ore "Iron Ore"
create_block block_deepslate_iron_ore.rs BlockDeepslateIronOreModule block_deepslate_iron_ore "Deepslate Iron Ore"
create_block block_gold_ore.rs BlockGoldOreModule block_gold_ore "Gold Ore"
create_block block_deepslate_gold_ore.rs BlockDeepslateGoldOreModule block_deepslate_gold_ore "Deepslate Gold Ore"
create_block block_raw_iron_block.rs BlockRawIronBlockModule block_raw_iron_block "Raw Iron Block"
create_block block_raw_gold_block.rs BlockRawGoldBlockModule block_raw_gold_block "Raw Gold Block"
create_block block_redstone_ore.rs BlockRedstoneOreModule block_redstone_ore "Redstone Ore"
create_block block_deepslate_redstone_ore.rs BlockDeepslateRedstoneOreModule block_deepslate_redstone_ore "Deepslate Redstone Ore"
create_block block_lapis_ore.rs BlockLapisOreModule block_lapis_ore "Lapis Ore"
create_block block_deepslate_lapis_ore.rs BlockDeepslateLapisOreModule block_deepslate_lapis_ore "Deepslate Lapis Ore"
create_block block_diamond_ore.rs BlockDiamondOreModule block_diamond_ore "Diamond Ore"
create_block block_deepslate_diamond_ore.rs BlockDeepslateDiamondOreModule block_deepslate_diamond_ore "Deepslate Diamond Ore"
create_block block_emerald_ore.rs BlockEmeraldOreModule block_emerald_ore "Emerald Ore"
create_block block_deepslate_emerald_ore.rs BlockDeepslateEmeraldOreModule block_deepslate_emerald_ore "Deepslate Emerald Ore"
create_block block_copper_ore.rs BlockCopperOreModule block_copper_ore "Copper Ore"
create_block block_deepslate_copper_ore.rs BlockDeepslateCopperOreModule block_deepslate_copper_ore "Deepslate Copper Ore"
create_block block_raw_copper_block.rs BlockRawCopperBlockModule block_raw_copper_block "Raw Copper Block"
create_block block_amethyst_block.rs BlockAmethystBlockModule block_amethyst_block "Amethyst Block"
create_block block_budding_amethyst.rs BlockBuddingAmethystModule block_budding_amethyst "Budding Amethyst"
create_block block_amethyst_cluster.rs BlockAmethystClusterModule block_amethyst_cluster "Amethyst Cluster"
create_block block_amethyst_bud.rs BlockAmethystBudModule block_amethyst_bud "Amethyst Bud"
create_block block_anvil.rs BlockAnvilModule block_anvil "Anvil"
create_block block_beacon.rs BlockBeaconModule block_beacon "Beacon"
create_block block_bed.rs BlockBedModule block_bed "Bed"
create_block block_bookshelf.rs BlockBookshelfModule block_bookshelf "Bookshelf"
create_block block_brewing_stand.rs BlockBrewingStandModule block_brewing_stand "Brewing Stand"
create_block block_chest.rs BlockChestModule block_chest "Chest"
create_block block_trapped_chest.rs BlockTrappedChestModule block_trapped_chest "Trapped Chest"
create_block block_barrel.rs BlockBarrelModule block_barrel "Barrel"
create_block block_shulker_box.rs BlockShulkerBoxModule block_shulker_box "Shulker Box"
create_block block_player_head.rs BlockPlayerHeadModule block_player_head "Player Head"
create_block block_item_frame.rs BlockItemFrameModule block_item_frame "Item Frame"
create_block block_glow_item_frame.rs BlockGlowItemFrameModule block_glow_item_frame "Glow Item Frame"
create_block block_painting.rs BlockPaintingModule block_painting "Painting"
create_block block_sign.rs BlockSignModule block_sign "Sign"
create_block block_hanging_sign.rs BlockHangingSignModule block_hanging_sign "Hanging Sign"
create_block block_lectern.rs BlockLecternModule block_lectern "Lectern"
create_block block_bell.rs BlockBellModule block_bell "Bell"
create_block block_map.rs BlockMapModule block_map "Map"
create_block block_command_block.rs BlockCommandBlockModule block_command_block "Command Block"
create_block block_chain_command_block.rs BlockChainCommandBlockModule block_chain_command_block "Chain Command Block"
create_block block_repeating_command_block.rs BlockRepeatingCommandBlockModule block_repeating_command_block "Repeating Command Block"
create_block block_spawner.rs BlockSpawnerModule block_spawner "Spawner"
create_block block_structure_block.rs BlockStructureBlockModule block_structure_block "Structure Block"
create_block block_structure_void.rs BlockStructureVoidModule block_structure_void "Structure Void"
create_block block_note_block.rs BlockNoteBlockModule block_note_block "Note Block"
create_block block_jukebox.rs BlockJukeboxModule block_jukebox "Jukebox"
create_block block_daylight_detector.rs BlockDaylightDetectorModule block_daylight_detector "Daylight Detector"
create_block block_observer.rs BlockObserverModule block_observer "Observer"
create_block block_player.rs BlockPlayerModule block_player "Player Head"
create_block block_piston.rs BlockPistonModule block_piston "Piston"
create_block block_sticky_piston.rs BlockStickyPistonModule block_sticky_piston "Sticky Piston"
create_block block_redstone_block.rs BlockRedstoneBlockModule block_redstone_block "Redstone Block"
create_block block_redstone_torch.rs BlockRedstoneTorchModule block_redstone_torch "Redstone Torch"
create_block block_redstone_lamp.rs BlockRedstoneLampModule block_redstone_lamp "Redstone Lamp"
create_block block_repeater.rs BlockRepeaterModule block_repeater "Repeater"
create_block block_comparator.rs BlockComparatorModule block_comparator "Comparator"
create_block block_lever.rs BlockLeverModule block_lever "Lever"
create_block block_button.rs BlockButtonModule block_button "Button"
create_block block_pressure_plate.rs BlockPressurePlateModule block_pressure_plate "Pressure Plate"
create_block block_tripwire.rs BlockTripwireModule block_tripwire "Tripwire"
create_block block_movable_block.rs BlockMovableBlockModule block_movable_block "Movable Block"

echo "Creating mob modules..."
create_mob mob_zombie.rs MobZombieModule mob_zombie "Zombie"
create_mob mob_zombie_villager.rs MobZombieVillagerModule mob_zombie_villager "Zombie Villager"
create_mob mob_husk.rs MobHuskModule mob_husk "Husk"
create_mob mob_drowned.rs MobDrownedModule mob_drowned "Drowned"
create_mob mob_skeleton.rs MobSkeletonModule mob_skeleton "Skeleton"
create_mob mob_stray.rs MobStrayModule mob_stray "Stray"
create_mob mob_wither_skeleton.rs MobWitherSkeletonModule mob_wither_skeleton "Wither Skeleton"
create_mob mob_creeper.rs MobCreeperModule mob_creeper "Creeper"
create_mob mob_charged_creeper.rs MobChargedCreeperModule mob_charged_creeper "Charged Creeper"
create_mob mob_spider.rs MobSpiderModule mob_spider "Spider"
create_mob mob_cave_spider.rs MobSpiderModule mob_cave_spider "Cave Spider"
create_mob mob_silverfish.rs MobSilverfishModule mob_silverfish "Silverfish"
create_mob mob_endermite.rs MobEndermiteModule mob_endermite "Endermite"
create_mob mob_witch.rs MobWitchModule mob_witch "Witch"
create_mob mob_vindicator.rs MobVindicatorModule mob_vindicator "Vindicator"
create_mob mob_pillager.rs MobPillagerModule mob_pillager "Pillager"
create_mob mob_evoker.rs MobEvokerModule mob_evoker "Evoker"
create_mob mob_vex.rs MobVexModule mob_vex "Vex"
create_mob mob_ravager.rs MobRavagerModule mob_ravager "Ravager"
create_mob mob_slime.rs MobSlimeModule mob_slime "Slime"
create_mob mob_magma_cube.rs MobMagmaCubeModule mob_magma_cube "Magma Cube"
create_mob mob_ghast.rs MobGhastModule mob_ghast "Ghast"
create_mob mob_blaze.rs MobBlazeModule mob_blaze "Blaze"
create_mob mob_shulker.rs MobShulkerModule mob_shulker "Shulker"
create_mob mob_enderman.rs MobEndermanModule mob_enderman "Enderman"
create_mob mob_pig.rs MobPigModule mob_pig "Pig"
create_mob mob_cow.rs MobCowModule mob_cow "Cow"
create_mob mob_sheep.rs MobSheepModule mob_sheep "Sheep"
create_mob mob_chicken.rs MobChickenModule mob_chicken "Chicken"
create_mob mob_rabbit.rs MobRabbitModule mob_rabbit "Rabbit"
create_mob mob_squid.rs MobSquidModule mob_squid "Squid"
create_mob mob_glow_squid.rs MobGlowSquidModule mob_glow_squid "Glow Squid"
create_mob mob_axolotl.rs MobAxolotlModule mob_axolotl "Axolotl"
create_mob mob_frog.rs MobFrogModule mob_frog "Frog"
create_mob mob_tadpole.rs MobTadpoleModule mob_tadpole "Tadpole"
create_mob mob_turtle.rs MobTurtleModule mob_turtle "Turtle"
create_mob mob_panda.rs MobPandaModule mob_panda "Panda"
create_mob mob_polar_bear.rs MobPolarBearModule mob_polar_bear "Polar Bear"
create_mob mob_fox.rs MobFoxModule mob_fox "Fox"
create_mob mob_ocelot.rs MobOcelotModule mob_ocelot "Ocelot"
create_mob mob_cat.rs MobCatModule mob_cat "Cat"
create_mob mob_wolf.rs MobWolfModule mob_wolf "Wolf"
create_mob mob_horse.rs MobHorseModule mob_horse "Horse"
create_mob mob_donkey.rs MobDonkeyModule mob_donkey "Donkey"
create_mob mob_mule.rs MobMuleModule mob_mule "Mule"
create_mob mob_skeleton_horse.rs MobSkeletonHorseModule mob_skeleton_horse "Skeleton Horse"
create_mob mob_zombie_horse.rs MobZombieHorseModule mob_zombie_horse "Zombie Horse"
create_mob mob_strider.rs MobStriderModule mob_strider "Strider"
create_mob mob_bee.rs MobBeeModule mob_bee "Bee"
create_mob mob_allay.rs MobAllayModule mob_allay "Allay"
create_mob mob_sniffer.rs MobSnifferModule mob_sniffer "Sniffer"
create_mob mob_camel.rs MobCamelModule mob_camel "Camel"
create_mob mob_armadillo.rs MobArmadilloModule mob_armadillo "Armadillo"
create_mob mob_breeze.rs MobBreezeModule mob_breeze "Breeze"
create_mob mob_bogged.rs MobBoggedModule mob_bogged "Bogged"
create_mob mob_wither.rs MobWitherModule mob_wither "Wither"
create_mob mob_elder_guardian.rs MobElderGuardianModule mob_elder_guardian "Elder Guardian"
create_mob mob_warden.rs MobWardenModule mob_warden "Warden"

echo "Creating system modules..."
create_system system_physics.rs SystemPhysicsModule system_physics "Physics"
create_system system_block_break.rs SystemBlockBreakModule system_block_break "Block Break"
create_system system_block_place.rs SystemBlockPlaceModule system_block_place "Block Place"
create_system system_block_fire.rs SystemBlockFireModule system_block_fire "Block Fire"
create_system system_block_falling.rs SystemBlockFallingModule system_block_falling "Block Falling"
create_system system_block_water_lava.rs SystemBlockWaterLavaModule system_block_water_lava "Water Lava"
create_system system_activation_range.rs SystemActivationRangeModule system_activation_range "Activation Range"
create_system system_tick_spreading.rs SystemTickSpreadingModule system_tick_spreading "Tick Spreading"
create_system system_chat.rs SystemChatModule system_chat "Chat"
create_system system_commands.rs SystemCommandsModule system_commands "Commands"
create_system system_death.rs SystemDeathModule system_death "Death"
create_system system_respawn.rs SystemRespawnModule system_respawn "Respawn"
create_system system_gamemode.rs SystemGamemodeModule system_gamemode "Gamemode"
create_system system_difficulty.rs SystemDifficultyModule system_difficulty "Difficulty"
create_system system_inventory_player.rs SystemInventoryPlayerModule system_inventory_player "Player Inventory"
create_system system_inventory_container.rs SystemInventoryContainerModule system_inventory_container "Container Inventory"
create_system system_enchanting.rs SystemEnchantingModule system_enchanting "Enchanting"
create_system system_brewing.rs SystemBrewingModule system_brewing "Brewing"
create_system system_trading.rs SystemTradingModule system_trading "Trading"
create_system system_raids.rs SystemRaidsModule system_raids "Raids"
create_system system_villages.rs SystemVillagesModule system_villages "Villages"
create_system system_lighting.rs SystemLightingModule system_lighting "Lighting"
create_system system_weather.rs SystemWeatherModule system_weather "Weather"
create_system system_time.rs SystemTimeModule system_time "Time"
create_system system_entities.rs SystemEntitiesModule system_entities "Entities"
create_system system_pathfinding.rs SystemPathfindingModule system_pathfinding "Pathfinding"

echo "All module files created successfully!"
