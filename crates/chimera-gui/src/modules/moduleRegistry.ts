import type {
    ModuleType,
    ModuleMetadata,
    ConfiguredModule,
    SearchGoalProfile,
    ScoringModule,
    ModuleParamsMap
} from '../types';

export const MODULE_REGISTRY: Record<ModuleType, ModuleMetadata> = {
    PillagerOutpost: {
        type: 'PillagerOutpost',
        name: '掠奪者前哨站 (Pillager Outpost)',
        category: 'overworld',
        icon: '🏹',
        badgeColor: 'bg-red-500/10 text-red-500 border-red-500/20',
        summary: '尋找多連哨站以建置極限堆疊突襲農場 (Stacking Raid Farm)',
        description: '評估玩家掛機半徑內的掠奪者前哨站數量。自動檢查排除半徑10區塊內的天然村莊干擾，確保突襲隊長能精準生成於單一維度。',
        mcMechanics: '突襲農場要求哨站周圍不得有天然村莊，否則村民床鋪會分散突襲中心點。連數越多，同一掛機點可驅動多個哨站塔樓。',
        formulaDisplay: 'Score = Weight × Base^(Count - 1) + Y_Bonus',
        defaultParams: {
            weight: 20.0,
            base_exponent: 2.0,
            max_afk_radius: 128.0,
            min_count: 1,
            prefer_low_y: false,
            y_weight: 1.0
        },
        paramFields: [
            { key: 'weight', label: '評分權重 (Weight)', description: '該模組在總評分中的基礎權重', type: 'number', min: 0, max: 100, step: 1, defaultValue: 20.0 },
            { key: 'base_exponent', label: '指數底數 (Base Exponent)', description: '多連結構的階乘增長倍率', type: 'number', min: 1, max: 5, step: 0.1, defaultValue: 2.0 },
            { key: 'max_afk_radius', label: '掛機半徑 (AFK Radius)', description: '以格為單位的最大玩家掛機判定圓半徑', type: 'number', min: 32, max: 256, step: 16, unit: 'm', defaultValue: 128.0 },
            { key: 'min_count', label: '最低連數要求 (Min Count)', description: '低於此數量的結構將不予計分', type: 'number', min: 1, max: 4, step: 1, defaultValue: 1 },
            { key: 'prefer_low_y', label: '優先低 Y 軸 (Prefer Low Y)', description: '是否計算低於基準高度(Y=72)之生怪效率加成', type: 'boolean', defaultValue: false },
            { key: 'y_weight', label: 'Y 軸加成權重 (Y Weight)', description: '低海拔高度對評分的獎勵權重', type: 'number', min: 0, max: 10, step: 0.5, defaultValue: 1.0 }
        ],
        perfCost: 'medium'
    },
    WitchHut: {
        type: 'WitchHut',
        name: '女巫小屋 (Swamp Hut)',
        category: 'overworld',
        icon: '🧙‍♀️',
        badgeColor: 'bg-purple-500/10 text-purple-500 border-purple-500/20',
        summary: '尋找雙連、三連或四連女巫小屋以建造極速紅石/螢石農場',
        description: '女巫小屋擁有7x9x7固定女巫刷怪箱，多個小屋聚集在128米內可由單一玩家同時驅動，產出海量紅石、螢石粉、火藥與糖。',
        mcMechanics: '在沼澤地生成。四連女巫小屋是技術生存界(TMC)的聖杯級結構。Minecraft 生怪算法效率與最高 Y 區塊成反比，若開掘至深層世界基岩層 (1.18+ Y=-64) 可獲極限理論生怪率。',
        formulaDisplay: 'Score = Weight × Base^(Count - 1) + Y_Weight × Σ Max(64 - Y_i, 0)',
        defaultParams: {
            weight: 15.0,
            base_exponent: 2.0,
            max_afk_radius: 128.0,
            min_count: 1,
            prefer_low_y: true,
            y_weight: 1.5
        },
        paramFields: [
            { key: 'weight', label: '評分權重 (Weight)', description: '基礎權重', type: 'number', min: 0, max: 100, step: 1, defaultValue: 15.0 },
            { key: 'base_exponent', label: '指數底數 (Base Exponent)', description: '連數指數加成倍率', type: 'number', min: 1, max: 5, step: 0.1, defaultValue: 2.0 },
            { key: 'max_afk_radius', label: '掛機半徑 (AFK Radius)', description: '判定圓半徑 (通常為 128 格球體)', type: 'number', min: 64, max: 160, step: 8, unit: 'm', defaultValue: 128.0 },
            { key: 'min_count', label: '最低連數要求 (Min Count)', description: '最少女巫小屋個數 (1~4)', type: 'number', min: 1, max: 4, step: 1, defaultValue: 1 },
            { key: 'prefer_low_y', label: '優先低 Y 軸 (Prefer Low Y)', description: '是否計算低於海平面(Y=64)之生怪效率加成 (貼近基岩最高加成)', type: 'boolean', defaultValue: true },
            { key: 'y_weight', label: 'Y 軸加成權重 (Y Weight)', description: '低於海平面每格深度的獎勵權重 (貼近基岩可達最大值)', type: 'number', min: 0, max: 10, step: 0.5, defaultValue: 1.5 }
        ],
        perfCost: 'low'
    },
    MultiSpawner: {
        type: 'MultiSpawner',
        name: '多重生怪磚重疊 (Multi-Spawner)',
        category: 'spawner',
        icon: '🔥',
        badgeColor: 'bg-amber-500/10 text-amber-500 border-amber-500/20',
        summary: '地牢生怪磚重疊 (骷髏/殭屍/蜘蛛多重掛機)',
        description: '尋找在地底或廢棄礦坑中，16格激活範圍內同時存在多個生怪磚的地點，可用於前期全自動經驗農場或箭矢/骨粉農場。',
        mcMechanics: '生怪磚只有在玩家距離其中心 16 格球體範圍內時才會開始運作刷怪。',
        formulaDisplay: 'Score = Weight × Base^(Count - 1)',
        defaultParams: {
            weight: 25.0,
            base_exponent: 2.5,
            activation_range: 16.0,
            mob_filter: [],
            min_count: 2
        },
        paramFields: [
            { key: 'weight', label: '評分權重 (Weight)', description: '基礎權重', type: 'number', min: 0, max: 100, step: 1, defaultValue: 25.0 },
            { key: 'base_exponent', label: '指數底數 (Base Exponent)', description: '每增加一個重疊生怪磚的得分倍率', type: 'number', min: 1, max: 5, step: 0.1, defaultValue: 2.5 },
            { key: 'activation_range', label: '激活半徑 (Activation Range)', description: '生怪磚觸發半徑 (預設為 16 格)', type: 'number', min: 8, max: 24, step: 1, unit: 'm', defaultValue: 16.0 },
            { key: 'min_count', label: '最少生怪磚數量', description: '要求至少幾重生怪磚重疊', type: 'number', min: 2, max: 5, step: 1, defaultValue: 2 }
        ],
        perfCost: 'high',
        experimental: true,
        unsupportedReason: '1.18–1.21 地牢採用 Xoroshiro128++ 與洞穴檢查，無法保證遊戲內可重現，已從預設評分移除。'
    },
    FortressCrossroads: {
        type: 'FortressCrossroads',
        name: '地獄堡壘十字路口 (Fortress Crossroads)',
        category: 'nether',
        icon: '💀',
        badgeColor: 'bg-stone-500/10 text-stone-400 border-stone-500/20',
        summary: '尋找密集十字路口堡壘以建造極限凋靈骷髏頭顱農場',
        description: '十字路口是凋靈骷髏生成權重最高的堡壘組件。位於靈魂沙峽谷或詭異森林的堡壘能享有極大刷怪率優勢。',
        mcMechanics: '靈魂沙峽谷(SSV)的普通怪物生成上限低且只有惡魂/骷髏，使得堡壘內部凋靈骷髏刷怪率暴增；詭異森林外部只生終界使者，能自然抑制非堡壘怪物。',
        formulaDisplay: 'Score = Weight × Base^(Crossroads - 1) × BiomeMultiplier',
        defaultParams: {
            weight: 15.0,
            base_exponent: 1.5,
            min_crossroads: 3,
            biome_bonus: {
                soul_sand_valley: 1.5,
                warped_forest: 3.0,
                nether_wastes: 1.0,
                crimson_forest: 1.0,
                basalt_deltas: 0.5
            },
            required_biome: null
        },
        paramFields: [
            { key: 'weight', label: '評分權重 (Weight)', description: '基礎權重', type: 'number', min: 0, max: 100, step: 1, defaultValue: 15.0 },
            { key: 'base_exponent', label: '指數底數 (Base Exponent)', description: '十字路口指數倍率', type: 'number', min: 1, max: 3, step: 0.1, defaultValue: 1.5 },
            { key: 'min_crossroads', label: '最少十字路口數', description: '堡壘必須具備的十字路口數量', type: 'number', min: 1, max: 10, step: 1, defaultValue: 3 }
        ],
        perfCost: 'medium'
    },
    BlazeSpawner: {
        type: 'BlazeSpawner',
        name: '多連烈焰使者生怪磚 (Blaze Spawner)',
        category: 'nether',
        icon: '🔥',
        badgeColor: 'bg-orange-500/10 text-orange-500 border-orange-500/20',
        summary: '地獄堡壘雙連或三連烈焰生怪磚',
        description: '尋找距離相近、可由單一掛機點同時激活的烈焰使者生怪磚，用於全自動烈焰棒/燃料/經驗農場。',
        mcMechanics: '地獄堡壘內部隨機生成 1~2 個（極少數 3 個）烈焰生怪磚組件。',
        formulaDisplay: 'Score = Weight × Base^(Count - 1)',
        defaultParams: {
            weight: 40.0,
            base_exponent: 2.0,
            min_count: 2
        },
        paramFields: [
            { key: 'weight', label: '評分權重 (Weight)', description: '基礎權重', type: 'number', min: 0, max: 100, step: 1, defaultValue: 40.0 },
            { key: 'base_exponent', label: '指數底數 (Base Exponent)', description: '多生怪磚指數乘數', type: 'number', min: 1, max: 4, step: 0.1, defaultValue: 2.0 },
            { key: 'min_count', label: '最少生怪磚數量', description: '要求至少生怪磚個數 (通常為 2)', type: 'number', min: 1, max: 3, step: 1, defaultValue: 2 }
        ],
        perfCost: 'medium'
    },
    SlimeProductivity: {
        type: 'SlimeProductivity',
        name: '史萊姆區塊產能 (Slime Chunk Density)',
        category: 'overworld',
        icon: '🟢',
        badgeColor: 'bg-emerald-500/10 text-emerald-500 border-emerald-500/20',
        summary: '尋找高密度群聚史萊姆區塊以打造工業級史萊姆球農場',
        description: '在給定區域（例如出生點或掛機點周圍）內滑動窗口掃描史萊姆區塊密度，找出相鄰群聚最多史萊姆區塊的黃金地點。',
        mcMechanics: '史萊姆區塊在主世界佔比約 10%，只受48位結構種子決定。Y<40層可無視亮度自然生成史萊姆。多個連貫區塊可簡化下挖與收集水流水道設計。',
        formulaDisplay: 'Score = Weight × Base^(PeakChunks - 1)',
        defaultParams: {
            weight: 15.0,
            base_exponent: 1.1,
            scan_radius: 128,
            window_size: 16
        },
        paramFields: [
            { key: 'weight', label: '評分權重 (Weight)', description: '基礎權重', type: 'number', min: 0, max: 100, step: 1, defaultValue: 15.0 },
            { key: 'base_exponent', label: '指數底數 (Base Exponent)', description: '每個額外史萊姆區塊的加成底數', type: 'number', min: 1, max: 2, step: 0.05, defaultValue: 1.1 },
            { key: 'scan_radius', label: '掃描半徑 (Scan Radius)', description: '圍繞原點掃描的區塊半徑 (chunks)', type: 'number', min: 32, max: 256, step: 16, unit: 'chunks', defaultValue: 128 },
            { key: 'window_size', label: '掛機窗口大小 (Window Size)', description: '玩家掛機能夠覆蓋的區塊寬度 (預設 16x16)', type: 'number', min: 8, max: 32, step: 2, unit: 'chunks', defaultValue: 16 }
        ],
        perfCost: 'low'
    },
    DistancePenalty: {
        type: 'DistancePenalty',
        name: '距離出生點懲罰 (Distance Penalty)',
        category: 'optimization',
        icon: '📍',
        badgeColor: 'bg-blue-500/10 text-blue-500 border-blue-500/20',
        summary: '優先挑選靠近世界原點 (0,0) 或世界出生點的優質種子',
        description: '根據結構群聚中心與世界原點的歐幾里得距離計算扣分，確保找到的理想結構無需長途奔波跋涉。',
        mcMechanics: '在單人或多人伺服器中，結構距離原點或出生點越近，前期發展和鐵路/地獄交通線鋪設越省時省力。',
        formulaDisplay: 'Score Penalty = -1 × Distance(blocks) × Weight',
        defaultParams: {
            weight: 0.5
        },
        paramFields: [
            { key: 'weight', label: '距離懲罰係數', description: '每遠離 1 格扣除的分數比例', type: 'number', min: 0.01, max: 5, step: 0.05, defaultValue: 0.5 }
        ],
        perfCost: 'low'
    },
    TwelveEyePortal: {
        type: 'TwelveEyePortal',
        name: '滿眼終界傳送門 (12-Eye Portal)',
        category: 'special',
        icon: '👁️',
        badgeColor: 'bg-teal-500/10 text-teal-500 border-teal-500/20',
        summary: '要塞天然激活的 12 眼或高眼數終界傳送門',
        description: '檢查要塞傳送門房間中天然已填入的終界之眼數量。天然12眼傳送門無需放置任何眼睛即可直接開啟終界！',
        mcMechanics: '每個傳送門框架有 10% 機率天然插有一顆終界之眼。天然12眼的機率為 10^(-12) 即一兆分之一，是速通玩家與奇蹟種子收藏家的頂級夢想。',
        formulaDisplay: 'Score = Weight × (Eyes / 12)',
        defaultParams: {
            weight: 200.0
        },
        paramFields: [
            { key: 'weight', label: '權重 (Weight)', description: '滿眼傳送門的滿額加分', type: 'number', min: 10, max: 1000, step: 10, defaultValue: 200.0 }
        ],
        perfCost: 'low',
        experimental: true,
        unsupportedReason: '1.18–1.21 要塞傳送門眼數未模擬完整拼圖佈局，無法保證遊戲內可重現，已從預設評分移除。'
    }
};

export function isModuleSupported(type: ModuleType): boolean {
    return Boolean(MODULE_REGISTRY[type] && !MODULE_REGISTRY[type].experimental);
}

export const SUPPORTED_MODULE_TYPES: ModuleType[] = (Object.keys(MODULE_REGISTRY) as ModuleType[])
    .filter(isModuleSupported);

export const SUPPORTED_MODULES: ModuleMetadata[] = SUPPORTED_MODULE_TYPES
    .map(type => MODULE_REGISTRY[type]);

export interface PresetDefinition {
    id: string;
    name: string;
    description: string;
    goodScore: number;
    targetScore: number;
    modules: ConfiguredModule[];
}

export const PRESET_DEFINITIONS: PresetDefinition[] = [
    {
        id: 'aic',
        name: 'AIC 智能自主評估 (Autonomous TMC Mode)',
        description: '全靠純演算法支撐：自動進行 MEC 幾何優化、生怪高度物理計算、村莊衝突排除、地獄交通綜效與等級自主評定',
        goodScore: 500,
        targetScore: 1000,
        modules: []
    },
    {
        id: 'redstone',
        name: '紅石與技術生存綜合配置 (TMC)',
        description: '四連女巫小屋 + 史萊姆高產區 + 突襲哨站 + 地獄十字路口堡壘',
        goodScore: 250,
        targetScore: 450,
        modules: [
            {
                id: 'mod_witch',
                type: 'WitchHut',
                enabled: true,
                alias: '極限四連女巫小屋',
                params: {
                    weight: 15.0,
                    base_exponent: 2.0,
                    max_afk_radius: 128.0,
                    min_count: 1,
                    prefer_low_y: true,
                    y_weight: 1.5
                }
            },
            {
                id: 'mod_slime',
                type: 'SlimeProductivity',
                enabled: true,
                alias: '密集史萊姆區塊群',
                params: {
                    weight: 15.0,
                    base_exponent: 1.1,
                    scan_radius: 128,
                    window_size: 16
                }
            },
            {
                id: 'mod_outpost',
                type: 'PillagerOutpost',
                enabled: true,
                alias: '多連突襲前哨站 (排除村莊)',
                params: {
                    weight: 20.0,
                    base_exponent: 2.0,
                    max_afk_radius: 128.0,
                    min_count: 1
                }
            },
            {
                id: 'mod_fortress',
                type: 'FortressCrossroads',
                enabled: true,
                alias: '靈魂沙峽谷高十字路口堡壘',
                params: {
                    weight: 15.0,
                    base_exponent: 1.5,
                    min_crossroads: 3,
                    biome_bonus: {
                        soul_sand_valley: 1.5,
                        warped_forest: 3.0,
                        nether_wastes: 1.0,
                        crimson_forest: 1.0,
                        basalt_deltas: 0.5
                    },
                    required_biome: null
                }
            },
            {
                id: 'mod_dist',
                type: 'DistancePenalty',
                enabled: true,
                alias: '世界原點距離控制',
                params: {
                    weight: 0.2
                }
            }
        ]
    },
    {
        id: 'speedrun',
        name: '速通專用配置 (SSG / Speedrun)',
        description: '地獄高十字路口堡壘 + 近距離雙烈焰生怪磚 + 出生點距離懲罰',
        goodScore: 180,
        targetScore: 350,
        modules: [
            {
                id: 'mod_fortress_sr',
                type: 'FortressCrossroads',
                enabled: true,
                alias: '高十字路口地獄堡壘',
                params: {
                    weight: 30.0,
                    base_exponent: 1.5,
                    min_crossroads: 3,
                    biome_bonus: {
                        soul_sand_valley: 1.5,
                        warped_forest: 3.0,
                        nether_wastes: 1.0,
                        crimson_forest: 1.0,
                        basalt_deltas: 0.5
                    },
                    required_biome: null
                }
            },
            {
                id: 'mod_blaze',
                type: 'BlazeSpawner',
                enabled: true,
                alias: '近距離雙烈焰生怪磚',
                params: {
                    weight: 50.0,
                    base_exponent: 2.0,
                    min_count: 2
                }
            },
            {
                id: 'mod_dist_sr',
                type: 'DistancePenalty',
                enabled: true,
                alias: '極限出生點距離懲罰',
                params: {
                    weight: 1.5
                }
            }
        ]
    },
    {
        id: 'slime',
        name: '極限史萊姆工廠特化 (Slime Specialist)',
        description: '超高密度史萊姆區塊集中掃描，打造世界級史萊姆產線',
        goodScore: 120,
        targetScore: 250,
        modules: [
            {
                id: 'mod_slime_spec',
                type: 'SlimeProductivity',
                enabled: true,
                alias: '超高密集史萊姆群 (16x16 窗口)',
                params: {
                    weight: 25.0,
                    base_exponent: 1.15,
                    scan_radius: 128,
                    window_size: 16
                }
            },
            {
                id: 'mod_dist_slime',
                type: 'DistancePenalty',
                enabled: true,
                alias: '出生點附近史萊姆區塊',
                params: {
                    weight: 0.5
                }
            }
        ]
    },
    {
        id: 'fortress',
        name: '地獄堡壘探險特化 (Fortress Explorer)',
        description: '大量十字路口 + 雙烈焰生怪磚 + 靈魂沙峽谷環境',
        goodScore: 150,
        targetScore: 300,
        modules: [
            {
                id: 'mod_cr_spec',
                type: 'FortressCrossroads',
                enabled: true,
                alias: '多十字路口堡壘',
                params: {
                    weight: 35.0,
                    base_exponent: 1.8,
                    min_crossroads: 4,
                    biome_bonus: {
                        soul_sand_valley: 2.0,
                        warped_forest: 2.5,
                        nether_wastes: 1.0,
                        crimson_forest: 1.0,
                        basalt_deltas: 0.5
                    },
                    required_biome: null
                }
            },
            {
                id: 'mod_blaze_spec',
                type: 'BlazeSpawner',
                enabled: true,
                alias: '雙連烈焰生怪磚',
                params: {
                    weight: 40.0,
                    base_exponent: 2.0,
                    min_count: 2
                }
            }
        ]
    },
    {
        id: 'custom',
        name: '自訂模組化搜尋 (Custom Search)',
        description: '自由組裝模組與參數，打造完全客製化的尋種配置',
        goodScore: 100,
        targetScore: 300,
        modules: []
    }
];

export function normalizeModuleType(typeStr: string): ModuleType {
    const clean = typeStr.replace(/[_\-\s]/g, '').toLowerCase();
    for (const key of Object.keys(MODULE_REGISTRY) as ModuleType[]) {
        if (key.toLowerCase() === clean) {
            return key;
        }
    }
    // Specific aliases
    if (clean === 'witch' || clean === 'witchhut' || clean === 'swamphut') return 'WitchHut';
    if (clean === 'outpost' || clean === 'pillageroutpost') return 'PillagerOutpost';
    if (clean === 'fortress' || clean === 'fortresscrossroads' || clean === 'crossroads') return 'FortressCrossroads';
    if (clean === 'blaze' || clean === 'blazespawner') return 'BlazeSpawner';
    if (clean === 'slime' || clean === 'slimeproductivity') return 'SlimeProductivity';
    if (clean === 'spawner' || clean === 'multispawner') return 'MultiSpawner';
    if (clean === 'portal' || clean === 'twelveeyeportal' || clean === '12eyeportal') return 'TwelveEyePortal';
    if (clean === 'distance' || clean === 'distancepenalty') return 'DistancePenalty';
    return 'WitchHut';
}

export function createConfiguredModule<T extends ModuleType>(type: T): ConfiguredModule<T> {
    const meta = MODULE_REGISTRY[type];
    const uniqueId = `mod_${type.toLowerCase()}_${Date.now()}_${Math.floor(Math.random() * 1000)}`;
    return {
        id: uniqueId,
        type,
        enabled: true,
        alias: meta.name.split(' (')[0],
        params: JSON.parse(JSON.stringify(meta.defaultParams)) as ModuleParamsMap[T]
    };
}

export function convertToSearchGoalProfile(modules: ConfiguredModule[]): SearchGoalProfile {
    const active = modules.filter(m => m.enabled && isModuleSupported(m.type));
    return {
        modules: active.map(m => ({
            type: m.type,
            params: m.params
        } as ScoringModule))
    };
}
