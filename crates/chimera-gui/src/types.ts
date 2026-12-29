export interface CoordinateBounds {
    min_x: number;
    max_x: number;
    min_z: number;
    max_z: number;
}

export interface NetherBiomeBonus {
    soul_sand_valley: number;
    warped_forest: number;
    nether_wastes: number;
    crimson_forest: number;
    basalt_deltas: number;
}

export type ModuleType = 
    | 'PillagerOutpost'
    | 'WitchHut'
    | 'MultiSpawner'
    | 'FortressCrossroads'
    | 'BlazeSpawner'
    | 'SlimeProductivity'
    | 'DistancePenalty'
    | 'TwelveEyePortal';

export interface PillagerOutpostParams {
    weight: number;
    base_exponent: number;
    max_afk_radius: number;
    min_count: number;
    prefer_low_y?: boolean;
    y_weight?: number;
}

export interface WitchHutParams {
    weight: number;
    base_exponent: number;
    max_afk_radius: number;
    min_count: number;
    prefer_low_y: boolean;
    y_weight: number;
}

export interface MultiSpawnerParams {
    weight: number;
    base_exponent: number;
    activation_range: number;
    mob_filter: string[];
    min_count: number;
}

export interface FortressCrossroadsParams {
    weight: number;
    base_exponent: number;
    min_crossroads: number;
    biome_bonus: NetherBiomeBonus;
    required_biome: string | null;
}

export interface BlazeSpawnerParams {
    weight: number;
    base_exponent: number;
    min_count: number;
}

export interface SlimeProductivityParams {
    weight: number;
    base_exponent: number;
    scan_radius: number;
    window_size: number;
}

export interface DistancePenaltyParams {
    weight: number;
}

export interface TwelveEyePortalParams {
    weight: number;
}

export interface ModuleParamsMap {
    PillagerOutpost: PillagerOutpostParams;
    WitchHut: WitchHutParams;
    MultiSpawner: MultiSpawnerParams;
    FortressCrossroads: FortressCrossroadsParams;
    BlazeSpawner: BlazeSpawnerParams;
    SlimeProductivity: SlimeProductivityParams;
    DistancePenalty: DistancePenaltyParams;
    TwelveEyePortal: TwelveEyePortalParams;
}

export type ScoringModule = 
    | { type: 'PillagerOutpost', params: PillagerOutpostParams }
    | { type: 'WitchHut', params: WitchHutParams }
    | { type: 'MultiSpawner', params: MultiSpawnerParams }
    | { type: 'FortressCrossroads', params: FortressCrossroadsParams }
    | { type: 'BlazeSpawner', params: BlazeSpawnerParams }
    | { type: 'SlimeProductivity', params: SlimeProductivityParams }
    | { type: 'DistancePenalty', params: DistancePenaltyParams }
    | { type: 'TwelveEyePortal', params: TwelveEyePortalParams };

export interface ConfiguredModule<T extends ModuleType = ModuleType> {
    id: string;
    type: T;
    enabled: boolean;
    alias?: string;
    params: ModuleParamsMap[T];
}

export interface SearchGoalProfile {
    modules: ScoringModule[];
}

export interface SearchProfileDto {
    target: string; // 'modular'
    threads: number;
    start_seed: number;
    end_seed: number;
    version: string;
    bounds: CoordinateBounds | null;
    goals: SearchGoalProfile;
    use_gpu: boolean;
}

export interface StandardProfileSchema {
    $schema: string;
    schemaVersion: '1.0';
    name: string;
    description: string;
    target: string;
    gameVersion: string;
    threads: number;
    useGpu: boolean;
    bounds: CoordinateBounds | null;
    scoreThresholds: {
        goodScore: number;
        targetScore: number;
    };
    modules: ConfiguredModule[];
}

export type ModuleCategory = 'overworld' | 'nether' | 'spawner' | 'optimization' | 'special';

export interface ModuleParamField {
    key: string;
    label: string;
    description: string;
    type: 'number' | 'boolean' | 'select' | 'multiselect';
    min?: number;
    max?: number;
    step?: number;
    unit?: string;
    options?: { label: string; value: any }[];
    defaultValue: any;
}

export interface ModuleMetadata {
    type: ModuleType;
    name: string;
    category: ModuleCategory;
    icon: string;
    badgeColor: string;
    summary: string;
    description: string;
    mcMechanics: string;
    formulaDisplay: string;
    defaultParams: any;
    paramFields: ModuleParamField[];
    perfCost: 'low' | 'medium' | 'high';
    experimental?: boolean;
    unsupportedReason?: string;
}

export interface StructureDto {
    kind: string;
    x: number;
    z: number;
    y: number | null;
    count: number | null;
    details: string | null;
}

export interface ModuleScoreDto {
    module_type: string;
    raw_value: number;
    weighted_score: number;
    details: string;
}

export interface SlimeHeatmapDto {
    origin_cx: number;
    origin_cz: number;
    width: number;
    height: number;
    bitmask: number[]; // u8 array
}

export interface SeedInfoDto {
    seed: string; // 64-bit seed stored as string to preserve 100% full precision without IEEE-754 truncation
    structures: StructureDto[];
    module_scores: ModuleScoreDto[];
    slime_heatmap: SlimeHeatmapDto | null;
    score: number;
    tier_grade?: string;
    afk_sweet_spot?: [number, number, number];
    nether_coords?: [number, number];
    synergy_multiplier?: number;
}

export interface TelemetryDto {
    seeds_evaluated: number;
    candidates_found: number;
    seeds_per_sec: number;
    elapsed_ms: number;
    best_score: number;
    active_modules: string[];
}

export interface LogMessageDto {
    level: string;
    message: string;
}

export interface MapStructureMarker {
    kind: string;
    name: string;
    x: number;
    y: number;
    z: number;
    icon: string;
    details?: string;
}

export interface BiomeReport {
    id: number;
    key: string;
    name: string;
    x: number;
    z: number;
}

export interface BiomeTileResult {
    width: number;
    height: number;
    scale: number;
    block_x: number;
    block_z: number;
    rgba_base64: string;
}
