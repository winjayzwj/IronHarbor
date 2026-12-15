pub type Cargo = [u32; 4];
pub type Crew = [u32; 3];
pub type Point = (f32, f32);
pub const GOODS: [&str; 4] = ["粮食", "木材", "钢材", "燃油"];
pub const UNITS: [&str; 3] = ["卫队", "工兵", "卡车"];
pub const OFFICERS: [&str; 4] = ["林岚", "老霍", "阿拓", "艾琳"];
pub const TRAITS: [&str; 4] = ["战力 +15%", "载重 +30%", "作业 −25%", "行军 −25%"];
pub const HOME: usize = 0;
pub const MILL: usize = 1;
pub const TOWN: usize = 6;
pub const PEAK: usize = 7;
pub const FORT: usize = 8;
pub const STATION: usize = 10;
pub const COUNT: usize = 32;

pub struct Site {
    pub name: &'static str,
    pub card: usize,
    pub tier: u32,
    pub defense: u32,
    pub resource: usize,
    pub rate: Cargo,
    pub detail: &'static str,
}

macro_rules! site {
    ($name:literal, $card:literal, $tier:literal, $def:literal, $res:literal, $rate:expr, $detail:literal) => {
        Site {
            name: $name,
            card: $card,
            tier: $tier,
            defense: $def,
            resource: $res,
            rate: $rate,
            detail: $detail,
        }
    };
}

pub static SITES: [Site; COUNT] = [
    site!("铁湾港", 0, 1, 0, 0, [0; 4], "你的司令部与物资集散地"),
    site!(
        "松溪林场",
        1,
        1,
        58,
        1,
        [0, 32, 0, 0],
        "河畔的老水车昼夜锯木"
    ),
    site!(
        "风车农场",
        2,
        1,
        70,
        0,
        [35, 0, 0, 0],
        "南岸的麦田能持续供粮"
    ),
    site!(
        "银脊矿山",
        3,
        2,
        130,
        2,
        [0, 0, 25, 0],
        "银脊山的矿石经铁路运出"
    ),
    site!(
        "赤岩油田",
        4,
        3,
        230,
        3,
        [0, 0, 0, 24],
        "控制油田能缓解远征消耗"
    ),
    site!(
        "东岸船坞",
        5,
        3,
        285,
        2,
        [0, 12, 21, 10],
        "起重机正吊起一批进港物资"
    ),
    site!(
        "石桥镇",
        6,
        2,
        175,
        0,
        [19, 15, 0, 0],
        "进攻北境要塞的第一处枢纽"
    ),
    site!(
        "北岭哨所",
        7,
        1,
        85,
        1,
        [0, 12, 6, 0],
        "控制北岭后，全队战力 +10%"
    ),
    site!(
        "北境要塞",
        8,
        5,
        670,
        2,
        [24, 24, 24, 24],
        "夺取石桥镇与枫林站，突入要塞"
    ),
    site!(
        "南岬哨所",
        7,
        2,
        145,
        3,
        [8, 0, 0, 13],
        "海湾南侧的补给前哨"
    ),
    site!(
        "枫林站",
        10,
        3,
        325,
        2,
        [0, 0, 15, 12],
        "进攻要塞的枢纽，行军用时 −15%"
    ),
    site!(
        "白塔灯台",
        11,
        1,
        68,
        0,
        [12, 0, 0, 6],
        "补给船在灯塔下卸货"
    ),
    site!(
        "湖畔农庄",
        2,
        1,
        82,
        0,
        [31, 0, 0, 0],
        "盐湖东面的谷物转运地"
    ),
    site!(
        "云杉林场",
        1,
        2,
        132,
        1,
        [0, 38, 0, 0],
        "早年移民在山下建起了锯木厂"
    ),
    site!(
        "西风哨塔",
        7,
        2,
        166,
        2,
        [0, 8, 15, 0],
        "北路物资在山脚下中转"
    ),
    site!("旧石矿坑", 3, 3, 225, 2, [0, 0, 42, 0], "北山最深处的矿脉"),
    site!("跃马镇", 6, 2, 149, 0, [21, 18, 0, 0], "铁路以西的一处小镇"),
    site!(
        "琥珀油井",
        4,
        2,
        197,
        3,
        [0, 0, 0, 19],
        "西岸第一座试采油井"
    ),
    site!(
        "金麦农庄",
        2,
        3,
        243,
        0,
        [56, 0, 0, 0],
        "风车将麦子磨成面粉"
    ),
    site!("海角集市", 6, 2, 176, 1, [16, 20, 0, 0], "南岬商队歇脚之处"),
    site!("山谷车站", 10, 3, 241, 2, [0, 0, 23, 15], "运矿列车的终点"),
    site!("长滩木屋", 1, 2, 145, 1, [0, 40, 0, 0], "南湾木材的集散地"),
    site!(
        "北隘营地",
        7,
        3,
        216,
        3,
        [10, 0, 0, 17],
        "山隘里备有燃油补给"
    ),
    site!(
        "峡谷矿场",
        3,
        4,
        332,
        2,
        [0, 0, 58, 0],
        "峡谷南面的一条裸露矿脉"
    ),
    site!("白桦农场", 2, 2, 162, 0, [39, 0, 0, 0], "平原上的良田"),
    site!("月牙湾镇", 6, 3, 289, 1, [24, 22, 0, 0], "湾区较大的定居点"),
    site!(
        "蓝松林场",
        1,
        3,
        225,
        1,
        [0, 47, 0, 0],
        "东部山麓的木材资源"
    ),
    site!(
        "黑水油井",
        4,
        4,
        395,
        3,
        [0, 0, 0, 48],
        "红帆军贮藏燃油的地方"
    ),
    site!("砂岩哨所", 7, 3, 310, 2, [0, 6, 22, 11], "东岸的山地前哨"),
    site!(
        "高原矿区",
        3,
        3,
        298,
        2,
        [0, 0, 51, 0],
        "矿车把铁矿运往南方"
    ),
    site!(
        "远湾货站",
        10,
        4,
        398,
        3,
        [0, 0, 23, 22],
        "东岸的远途转运站"
    ),
    site!("雪松庄园", 2, 2, 155, 0, [36, 8, 0, 0], "北部农庄的冬藏地"),
];

pub fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

pub struct Project {
    pub name: &'static str,
    pub detail: &'static str,
    pub cost: Cargo,
    pub seconds: u32,
    pub max: u32,
    pub art: usize,
}
macro_rules! project {
    ($name:literal,$detail:literal,$cost:expr,$s:literal,$cap:literal,$art:literal) => {
        Project {
            name: $name,
            detail: $detail,
            cost: $cost,
            seconds: $s,
            max: $cap,
            art: $art,
        }
    };
}
pub const STUDY: usize = 7;
pub const FACILITIES: usize = 12;
pub static PROJECTS: [Project; FACILITIES] = [
    project!(
        "司令部",
        "每级多开 1 支行军队列，解锁设施上限",
        [150, 300, 180, 40],
        75,
        3,
        0
    ),
    project!("谷仓", "粮食产量每分钟增加 18", [30, 110, 45, 0], 34, 5, 2),
    project!("木材厂", "木材产量每分钟增加 16", [75, 60, 40, 5], 34, 5, 1),
    project!(
        "炼钢厂",
        "钢材产量每分钟增加 13",
        [95, 160, 50, 15],
        44,
        5,
        3
    ),
    project!(
        "储油站",
        "燃油产量每分钟增加 10",
        [90, 120, 85, 0],
        44,
        5,
        4
    ),
    project!(
        "仓库",
        "每种资源的容量增加 2,000",
        [95, 155, 55, 10],
        40,
        5,
        5
    ),
    project!(
        "训练营",
        "扩充 35 个名额，加快整备",
        [95, 130, 85, 25],
        46,
        5,
        9
    ),
    project!("联合指挥", "全队战力增加 12%", [100, 90, 150, 40], 60, 4, 0),
    project!("重载车轴", "全队载重增加 20%", [80, 120, 135, 30], 46, 4, 9),
    project!(
        "轻装行军",
        "单程用时缩短 10%",
        [140, 110, 95, 55],
        58,
        4,
        10
    ),
    project!(
        "野外工程",
        "野外采集量增加 15%",
        [120, 100, 85, 40],
        56,
        4,
        1
    ),
    project!(
        "海岸电台",
        "各据点守备增加 45 点",
        [170, 110, 160, 55],
        60,
        4,
        7
    ),
];
pub const TRAINING: [Cargo; 3] = [[16, 3, 8, 1], [12, 8, 6, 2], [7, 10, 24, 12]];
pub const GATHER_TIMES: [u32; 3] = [30, 180, 1800];
pub const GATHER_NAMES: [&str; 3] = ["快速", "标准", "驻留"];
pub const SPEEDS: [u32; 4] = [1, 4, 12, 30];

pub fn duration(t: u64) -> String {
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}
pub fn cargo_text(amounts: Cargo) -> String {
    amounts
        .iter()
        .enumerate()
        .filter(|(_, v)| **v > 0)
        .map(|(i, v)| format!("{} +{}", GOODS[i], v))
        .collect::<Vec<_>>()
        .join("  ")
}
