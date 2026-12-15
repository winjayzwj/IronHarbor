use crate::{
    draw::*,
    ui::{Action, Harbor, Tab},
};
use Action::*;
use Button::*;
use Face::*;
use iron_harbor::combat::{ADVERSARIES, FLAGS, ResultKind};
use iron_harbor::{
    game::*,
    sea::{activity, overseas, place_name},
    world::*,
};

impl Harbor {
    pub fn dialog(&self, p: &mut Pen) {
        if self.tab == Tab::Shipyard {
            self.yard_dialog(p);
            return;
        }
        let g = self.game();
        let l = self.layout;
        let all = rect(0., 0., l.w, l.h);
        p.wash(all, 0x04121b, 184);
        let (w, h) = match self.tab {
            Tab::Intel => (768., 528.),
            Tab::Confirm => (534., 363.),
            Tab::Officers => (792., 499.),
            Tab::Drills => (987., 640.),
            Tab::Victory => (670., 602.),
            Tab::Settings => (764., 545.),
            Tab::Campaign => (844., 598.),
            Tab::Help => (804., 528.),
            Tab::Army => (862., 502.),
            Tab::Resources => (742., 497.),
            Tab::Tech => (854., 572.),
            Tab::Mail => (854., 616.),
            Tab::Orders => (818., 612.),
            Tab::Frontline => (870., 614.),
            _ => return,
        };
        let r = rect((l.w - w) / 2., (l.h - h) / 2., w, h);
        p.hit(all, Backdrop);
        p.hit(r, Surface);
        p.wash(rect(r.x - 6., r.y + 4., w + 12., h + 7.), SHADOW, 130);
        p.frame(r.inset(-3.), INK, SHADOW, 7.);
        p.frame(r, PANEL, 0x66828b, 5.);
        p.fill(rect(r.x + 1., r.y + 2., w - 2., 57.), DARK);
        p.fill(rect(r.x + 1., r.y + 59., w - 2., 2.), 0x927644);
        p.icon(self.tab.icon(), r.x + 35., r.y + 30., 36.);
        p.left(
            self.tab.title(),
            r.x + 65.,
            r.y + 30.,
            235.,
            21.,
            TEXT,
            Strong,
        );
        let status = match self.tab {
            Tab::Mail => format!("按时间倒序   /   最近 {} 封", g.reports.len()),
            Tab::Campaign => format!(
                "{}  ·  已控制 {}/31",
                if g.hard { "困难" } else { "标准" },
                g.control()
            ),
            Tab::Drills => format!(
                "演习记录   {} / 18 星    ·    战役已冻结",
                self.book.medals.iter().sum::<u8>()
            ),
            Tab::Army => format!(
                "编制   {} / {}      训练营 Lv.{}",
                g.enlisted(),
                g.bunks(),
                g.levels[6]
            ),
            Tab::Tech => format!("司令部 Lv.{}     独立科研队列", g.levels[0]),
            Tab::Frontline => format!(
                "出营 {}   ·   敌军 {}    /    第 {} 波",
                self.war().deployed(),
                self.war().red_count(),
                self.war().wave
            ),
            Tab::Orders => format!("已出发   {} / {} 支队伍", g.marches.len(), g.lanes()),
            Tab::Resources => format!("仓库 Lv.{}   /   单项上限 {}", g.levels[5], g.limit()),
            Tab::Officers => "每完成 3 次行动升一级，战力增加 3%".into(),
            Tab::Help => [
                "实时指挥",
                "基础操作",
                "战役规则",
                "远洋通商",
                "交锋与演习",
                "指挥快捷键",
            ][self.page.min(5)]
            .into(),
            Tab::Settings => "铁湾远征  ·  1.4".into(),
            _ => String::new(),
        };
        p.right(
            &status,
            r.x + w - 75.,
            r.y + 30.,
            w - 345.,
            13.,
            SOFT,
            Strong,
        );
        p.button(
            rect(r.x + w - 50., r.y + 13., 35., 35.),
            Close,
            "×",
            Quiet,
            20.,
        );
        let body = rect(r.x + 22., r.y + 80., w - 44., h - 101.);
        match self.tab {
            Tab::Drills => self.drill_dialog(p, body),
            Tab::Tech => self.technology(p, body),
            Tab::Army => self.army(p, body),
            Tab::Orders => self.expeditions(p, body),
            Tab::Frontline => self.frontline_list(p, body),
            Tab::Mail => self.reports(p, body),
            Tab::Campaign => self.objectives(p, body),
            Tab::Help => self.guide(p, body),
            Tab::Settings => self.settings(p, body),
            Tab::Officers => self.officers(p, body),
            Tab::Confirm => self.confirm(p, body),
            Tab::Intel => self.intel(p, body),
            Tab::Resources => self.warehouse(p, body),
            Tab::Victory => self.victory(p, body),
            _ => {}
        }
    }
    fn officers(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let stride = (r.w + 12.) / 4.;
        for (i, name) in OFFICERS.iter().enumerate() {
            let x = r.x + i as f32 * stride;
            let area = rect(x, r.y, stride - 12., r.h);
            let selected = i == self.plan.officer;
            let free = g.free(i);
            p.frame(area, DARK, if selected { GOLD } else { LINE }, 3.);
            let width = area.w - 20.;
            p.portrait(
                i,
                rect(x + 10., r.y + 10., width, width),
                if selected { GOLD } else { LINE },
            );
            p.left(name, x + 12., r.y + 188., 90., 18., TEXT, Strong);
            p.right(
                &format!("Lv.{}", g.rank(i)),
                x + area.w - 12.,
                r.y + 188.,
                65.,
                14.,
                GOLD,
                Mono,
            );
            p.left(TRAITS[i], x + 12., r.y + 218., width, 14., MINT, Strong);
            let detail = if g.front.recovery[i] > g.time {
                format!("休整  {}", duration(g.front.recovery[i] - g.time))
            } else if g.rank(i) == 10 {
                "满级".into()
            } else {
                format!("历练   {} / 3", g.experience[i] % 3)
            };
            p.left(&detail, x + 12., r.y + 241., width, 13., SOFT, Body);
            let skill = iron_harbor::combat::SIGNATURES[i];
            p.rule(x + 12., r.y + 261., width - 4.);
            p.left(skill.0, x + 12., r.y + 283., width, 15., GOLD, Strong);
            p.left(
                [
                    "增伤 45%   士气 +6",
                    "减伤 58%   士气 +12",
                    "整修幸存者，减伤 25%",
                    "敌士气 −16   增伤 15%",
                ][i],
                x + 12.,
                r.y + 308.,
                width,
                12.5,
                TEXT,
                Body,
            );
            p.button(
                rect(x + 10., r.y + 337., width, 44.),
                Officer(i),
                if g.front.recovery[i] > g.time {
                    "休整中"
                } else if !free {
                    "外勤中"
                } else if selected {
                    "当前带队"
                } else {
                    "选择"
                },
                if !free {
                    Disabled
                } else if selected {
                    Active
                } else {
                    Gold
                },
                15.,
            );
        }
    }
    fn technology(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        for (i, item) in PROJECTS.iter().enumerate().skip(STUDY) {
            let y = r.y + (i - STUDY) as f32 * 94.;
            let row = rect(r.x, y, r.w, 86.);
            p.frame(row, DARK, LINE, 3.);
            p.card(item.art, rect(r.x + 5., y + 5., 118., 76.));
            p.left(item.name, r.x + 140., y + 26., 94., 17., TEXT, Strong);
            p.left(
                &format!("Lv.{}", g.levels[i]),
                r.x + 236.,
                y + 26.,
                70.,
                13.,
                GOLD,
                Mono,
            );
            p.left(item.detail, r.x + 140., y + 56., 246., 13., SOFT, Body);
            let max = g.levels[i] >= item.max;
            if let Some(j) = g.jobs[1].filter(|j| j.item == i) {
                p.left("研究中", r.x + 393., y + 29., 135., 14., MINT, Strong);
                p.right(
                    &duration(j.end - g.time),
                    r.x + r.w - 25.,
                    y + 29.,
                    115.,
                    15.,
                    MINT,
                    Mono,
                );
                p.bar(
                    rect(r.x + 393., y + 54., r.w - 418., 7.),
                    j.progress(self.time()),
                    MINT,
                );
            } else {
                if !max {
                    p.costs(g.project_cost(i), g.stores, r.x + 383., y + 30., 278.);
                    p.left(
                        &format!("耗时 {}", duration(g.project_time(i) as u64)),
                        r.x + 386.,
                        y + 58.,
                        221.,
                        12.,
                        SOFT,
                        Strong,
                    );
                }
                let why = g.project_issue(i);
                p.button(
                    rect(r.x + r.w - 133., y + 22., 118., 44.),
                    Start(i),
                    why.unwrap_or("开始研究"),
                    if why.is_some() { Disabled } else { Gold },
                    14.,
                );
            }
        }
    }
    fn army(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let a = self.amount;
        p.left("每批整备数量", r.x, r.y + 17., 133., 15., TEXT, Strong);
        p.button(rect(r.x + 125., r.y, 34., 35.), Amount(-1), "−", Base, 18.);
        p.center(
            &a.to_string(),
            rect(r.x + 161., r.y, 60., 34.),
            18.,
            GOLD,
            Mono,
        );
        p.button(rect(r.x + 223., r.y, 34., 35.), Amount(1), "+", Base, 18.);
        p.button(rect(r.x + 271., r.y, 45., 35.), Amount(5), "+5", Quiet, 14.);
        p.button(
            rect(r.x + 322., r.y, 53., 35.),
            Amount(10),
            "+10",
            Quiet,
            14.,
        );
        if let Some(j) = g.jobs[2] {
            p.right(
                &format!(
                    "{} × {}   还需 {}",
                    UNITS[j.item],
                    j.count,
                    duration(j.end - g.time)
                ),
                r.x + r.w,
                r.y + 11.,
                335.,
                14.,
                MINT,
                Strong,
            );
            p.bar(
                rect(r.x + r.w - 230., r.y + 27., 230., 6.),
                j.progress(self.time()),
                MINT,
            );
        } else {
            p.right(
                "点击「整备」开始训练，完成后自动归队",
                r.x + r.w,
                r.y + 18.,
                360.,
                13.,
                SOFT,
                Body,
            );
        }
        for i in 0..3 {
            let y = r.y + 54. + i as f32 * 117.;
            p.frame(rect(r.x, y, r.w, 106.), DARK, LINE, 4.);
            p.icon(4 + i, r.x + 55., y + 52., 71.);
            p.left(UNITS[i], r.x + 111., y + 25., 74., 18., TEXT, Strong);
            p.left(
                &format!("待命 {}", g.stationed[i]),
                r.x + 178.,
                y + 25.,
                103.,
                13.,
                MINT,
                Strong,
            );
            p.left(
                [
                    "每单位战力 10   载重 5",
                    "每单位战力 5   载重 18",
                    "每单位战力 2   载重 75",
                ][i],
                r.x + 111.,
                y + 54.,
                215.,
                14.,
                TEXT,
                Strong,
            );
            p.left(
                [
                    "适合占领与防守",
                    "增加每批可采集的物资",
                    "为采集和掠夺提供运力",
                ][i],
                r.x + 111.,
                y + 79.,
                226.,
                13.,
                SOFT,
                Body,
            );
            let cost = TRAINING[i].map(|n| n * a);
            p.costs(cost, g.stores, r.x + 343., y + 38., 303.);
            p.left(
                &format!(
                    "整备 {} 个   ·   耗时 {}",
                    a,
                    duration(g.train_time(i, a) as u64)
                ),
                r.x + 345.,
                y + 70.,
                270.,
                13.,
                SOFT,
                Strong,
            );
            let blocked = if g.jobs[2].is_some() {
                Some("整备中")
            } else if g.bunks() < g.enlisted() + a {
                Some("编制不足")
            } else if !g.can_pay(cost) {
                Some("物资不足")
            } else {
                None
            };
            p.button(
                rect(r.x + r.w - 141., y + 30., 122., 46.),
                Train(i),
                blocked.unwrap_or("整备"),
                if blocked.is_some() { Disabled } else { Gold },
                15.,
            );
        }
    }
    fn expeditions(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let (x, y, w) = (r.x, r.y, r.w);
        if let Some(t) = g.threat {
            p.frame(rect(x, y, w, 54.), 0x522f2b, 0x985648, 4.);
            p.left(
                &format!(
                    "{}告急 · 反攻倒计时 {}",
                    SITES[t.site].name,
                    duration(t.due - g.time)
                ),
                x + 18.,
                y + 27.,
                329.,
                16.,
                RED,
                Strong,
            );
            p.left(
                &format!("守备 {}   敌军 {}", g.defense(t.site), t.power),
                x + 376.,
                y + 27.,
                210.,
                14.,
                TEXT,
                Strong,
            );
            p.button(
                rect(x + w - 133., y + 9., 119., 37.),
                Jump(t.site),
                "前往据点",
                Danger,
                14.,
            );
        } else {
            p.frame(rect(x, y, w, 54.), DARK, LINE, 4.);
            p.icon(7, x + 27., y + 27., 33.);
            p.left(
                &format!(
                    "地图出营  {}    /    敌军  {}    ·    按 N 查看前线",
                    self.war().deployed(),
                    self.war().red_count()
                ),
                x + 54.,
                y + 27.,
                520.,
                14.,
                SOFT,
                Body,
            );
            p.button(
                rect(x + w - 152., y + 8., 139., 38.),
                Open(Tab::Frontline),
                "前线态势   N",
                Active,
                14.,
            );
        }
        if g.marches.is_empty() {
            p.card(9, rect(x, y + 72., w, 230.));
            p.center("后勤队列空闲", rect(x, y + 324., w, 34.), 20., TEXT, Strong);
            p.center(
                "地图部队可在前线态势中查看和调动。",
                rect(x, y + 365., w, 29.),
                15.,
                SOFT,
                Body,
            );
            p.button(
                rect(x + w * 0.5 - 100., y + 438., 200., 50.),
                Close,
                "返回地图",
                Gold,
                16.,
            );
            return;
        }
        for i in 0..4 {
            let y = y + 70. + i as f32 * 111.;
            let item = rect(x, y, w, 100.);
            if let Some(m) = g.marches.get(i) {
                let dest = m.plan.dest;
                p.frame(item, DARK, LINE, 4.);
                p.hit(item, Jump(dest));
                p.portrait(m.plan.officer, rect(x + 12., y + 13., 73., 73.), LINE);
                p.left(
                    &format!(
                        "{}   /   {}{}",
                        OFFICERS[m.plan.officer],
                        activity(m.plan),
                        place_name(dest)
                    ),
                    x + 103.,
                    y + 22.,
                    290.,
                    16.,
                    TEXT,
                    Strong,
                );
                p.left(
                    &format!("{}  {}", m.phase(), duration(m.until - g.time)),
                    x + 390.,
                    y + 22.,
                    190.,
                    14.,
                    MINT,
                    Strong,
                );
                p.right(
                    &format!("回港 {}", duration(m.eta() - g.time)),
                    x + w - 18.,
                    y + 22.,
                    165.,
                    13.,
                    SOFT,
                    Strong,
                );
                p.bar(
                    rect(x + 104., y + 43., w - 244., 6.),
                    m.progress(self.time()),
                    MINT,
                );
                let line = if m.leg == Leg::Back && m.carried != [0; 4] {
                    cargo_text(m.carried)
                } else {
                    format!(
                        "卫队 {}     工兵 {}     卡车 {}      /      战力 {}     载重 {}",
                        m.plan.crew[0], m.plan.crew[1], m.plan.crew[2], m.quote.power, m.quote.load
                    )
                };
                p.left(&line, x + 103., y + 72., w - 236., 14., SOFT, Strong);
                if let Some(b) = g.live_at(dest) {
                    p.button(
                        rect(x + w - 118., y + 42., 100., 40.),
                        Watch(b.id),
                        "指挥",
                        Gold,
                        14.,
                    );
                } else if m.leg == Leg::Back {
                    p.button(
                        rect(x + w - 118., y + 42., 100., 40.),
                        Jump(dest),
                        "定位",
                        Base,
                        14.,
                    );
                } else {
                    p.button(
                        rect(x + w - 118., y + 42., 100., 40.),
                        Recall(m.id),
                        "召回",
                        Base,
                        14.,
                    );
                }
            } else {
                p.frame(item, PANEL, LINE, 3.);
                let unlocked = i < g.lanes();
                p.left(
                    &format!("0{}", i + 1),
                    x + 24.,
                    y + 50.,
                    75.,
                    24.,
                    MUTED,
                    Mono,
                );
                p.left(
                    if unlocked {
                        "队列空闲"
                    } else {
                        "升级司令部以解锁"
                    },
                    x + 104.,
                    y + 50.,
                    380.,
                    15.,
                    SOFT,
                    Strong,
                );
                p.button(
                    rect(x + w - 118., y + 29., 100., 42.),
                    if unlocked { Close } else { Open(Tab::Build) },
                    if unlocked { "去派遣" } else { "去建设" },
                    Quiet,
                    14.,
                );
            }
        }
    }
    fn pager(&self, p: &mut Pen, r: Rect) {
        let n = self.page_count();
        let (x, y) = (r.mid().0, r.y + r.h - 36.);
        p.button(
            rect(x - 128., y, 79., 36.),
            Turn(-1),
            "上一页",
            if self.page == 0 { Disabled } else { Base },
            14.,
        );
        p.center(
            &format!("{} / {n}", self.page + 1),
            rect(x - 49., y, 98., 36.),
            14.,
            TEXT,
            Mono,
        );
        p.button(
            rect(x + 49., y, 79., 36.),
            Turn(1),
            "下一页",
            if self.page + 1 < n { Disabled } else { Base },
            14.,
        );
    }
    fn reports(&self, p: &mut Pen, r: Rect) {
        for (i, item) in self
            .game()
            .reports
            .iter()
            .skip(6 * self.page)
            .take(6)
            .enumerate()
        {
            let (x, y, w) = (r.x, r.y + 77. * i as f32, r.w);
            let row = rect(x, y, w, 69.);
            let c = report_color(item.channel);
            let replay = self.game().front.event(item.id);
            let target = replay.map(Watch).unwrap_or(Jump(item.site));
            p.frame(
                row,
                if p.hover == Some(target) { LITE } else { DARK },
                LINE,
                3.,
            );
            p.hit(row, target);
            p.fill(rect(x + 1., y + 1., 3., 67.), c);
            p.left(
                report_tag(item.channel),
                x + 19.,
                y + 33.,
                64.,
                15.,
                c,
                Strong,
            );
            p.left(&item.title, x + 88., y + 20., w - 250., 16., TEXT, Strong);
            p.left(&item.line, x + 88., y + 47., w - 134., 13.5, SOFT, Body);
            p.right(
                &duration(item.at),
                x + w - 38.,
                y + 20.,
                153.,
                13.,
                MUTED,
                Mono,
            );
            if replay.is_some() {
                p.button(
                    rect(x + w - 99., y + 34., 86., 28.),
                    target,
                    if cfg!(target_os = "windows") {
                        "回放  ▶"
                    } else {
                        "回放  ▸"
                    },
                    Active,
                    12.,
                );
            } else {
                p.right("›", x + w - 14., y + 34., 23., 23., SOFT, Strong);
            }
        }
        self.pager(p, r);
    }
    fn objectives(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let (x, y, w) = (r.x, r.y, r.w);
        p.card(if g.owns(FORT) { 11 } else { 8 }, rect(x, y, 266., 158.));
        p.left(g.campaign_name(), x, y + 187., 241., 23., GOLD, Title);
        let story = if g.winter {
            [
                "海湾封冻，各产地产量下降 20%。",
                "夺回灯台，运送救援物资恢复生产。",
                "控制赤岩油田和东岸船坞，最后",
                "夺取北境要塞，重新开放航道。",
            ]
        } else {
            [
                "敌军扼守北境要塞，切断了海湾的",
                "铁路补给。先在西岸积蓄物资，再",
                "跨过石桥镇，占住枫林站，向山顶",
                "发起最后一次远征。",
            ]
        };
        for (i, line) in story.iter().enumerate() {
            p.left(line, x, y + 224. + i as f32 * 25., 265., 14., TEXT, Body);
        }
        p.left(
            &format!(
                "夺取据点  {}     成功防守  {}",
                g.record.captures, g.record.defended
            ),
            x,
            y + 347.,
            261.,
            14.,
            MINT,
            Strong,
        );
        p.left(
            &format!("累计运回物资  {}", g.record.delivered),
            x,
            y + 376.,
            261.,
            14.,
            MINT,
            Strong,
        );
        let [a, b, v] = g.front.casualties;
        p.left(
            &format!("远征阵亡 {} 人    损车 {} 辆", a + b, v),
            x,
            y + 405.,
            262.,
            14.,
            RED,
            Strong,
        );
        p.button(
            rect(x, y + r.h - 57., 266., 53.),
            if g.owns(FORT) {
                Open(Tab::Victory)
            } else {
                Objective
            },
            if g.owns(FORT) {
                "查看战役成果"
            } else {
                "前往当前目标   ›"
            },
            Gold,
            16.,
        );
        let a = x + 291.;
        let rw = w - 291.;
        for (i, (title, detail, reward)) in g.quests().iter().enumerate() {
            let row = rect(a, y + i as f32 * 71., rw, 64.);
            let done = g.record.rewards & (1 << i) != 0;
            let active = g.objective() == Some(i);
            let c = if active {
                GOLD
            } else if done {
                MINT
            } else {
                MUTED
            };
            p.frame(
                row,
                if active { 0x334343 } else { DARK },
                if active { GOLD } else { LINE },
                3.,
            );
            p.center(
                &if done && !active {
                    "✓".into()
                } else {
                    format!("{:02}", i + 1)
                },
                rect(a, row.y, 52., 64.),
                16.,
                c,
                Strong,
            );
            p.left(title, a + 57., row.y + 19., 159., 15., c, Strong);
            p.left(detail, a + 57., row.y + 44., rw - 74., 13., TEXT, Body);
            if done {
                p.right(
                    if active { "重新夺回" } else { "已达成" },
                    a + rw - 14.,
                    row.y + 19.,
                    135.,
                    13.,
                    c,
                    Strong,
                );
            } else {
                p.costs(*reward, [u32::MAX; 4], a + rw - 266., row.y + 19., 259.);
            }
        }
    }
    fn settings(&self, p: &mut Pen, r: Rect) {
        let b = &self.book;
        let (x, y, w) = (r.x, r.y, r.w);
        p.left("声音与画面", x, y + 15., 144., 16., TEXT, Strong);
        p.button(
            rect(x + 154., y, 154., 38.),
            Audio,
            if b.sound {
                "声音   开"
            } else {
                "声音   关"
            },
            if b.sound { Active } else { Base },
            14.,
        );
        p.button(
            rect(x + 320., y, 171., 38.),
            Reduced,
            if b.reduced {
                "减少动态效果   开"
            } else {
                "减少动态效果   关"
            },
            if b.reduced { Active } else { Base },
            14.,
        );
        p.button(
            rect(x + 505., y, w - 505., 38.),
            Open(Tab::Help),
            "查看指挥手册   ›",
            Base,
            14.,
        );
        p.rule(x, y + 61., w);
        p.left("本机战役", x, y + 91., 138., 18., GOLD, Strong);
        p.left(
            "切换后，原战役冻结。",
            x + 99.,
            y + 91.,
            200.,
            13.,
            SOFT,
            Body,
        );
        p.button(
            rect(x + w - 394., y + 73., 213., 37.),
            Scenario,
            if self.new_winter {
                "新战役   破冰行动 · 冬"
            } else {
                "新战役   潮汐行动 · 夏"
            },
            Active,
            14.,
        );
        p.button(
            rect(x + w - 166., y + 73., 166., 37.),
            Difficulty,
            if self.new_hard {
                "新战役难度   困难"
            } else {
                "新战役难度   标准"
            },
            Quiet,
            14.,
        );
        for idx in 0..3 {
            let i = self.page * 3 + idx;
            let cy = y + 126. + idx as f32 * 77.;
            let row = rect(x, cy, w, 69.);
            let current = b.current == i;
            let game = if current {
                Some(&b.game)
            } else {
                b.inactive[i].as_deref()
            };
            p.frame(row, DARK, if current { GOLD } else { LINE }, 4.);
            p.left(
                &format!("{:02}", i + 1),
                x + 17.,
                cy + 34.,
                51.,
                19.,
                if current { GOLD } else { MUTED },
                Mono,
            );
            if let Some(g) = game {
                p.card(
                    if g.owns(FORT) { 11 } else { 0 },
                    rect(x + 62., cy + 7., 109., 55.),
                );
                p.left(
                    &format!(
                        "{} · {}{}",
                        g.campaign_name(),
                        if g.hard { "困难" } else { "标准" },
                        if g.owns(FORT) { " · 已胜利" } else { "" }
                    ),
                    x + 188.,
                    cy + 21.,
                    322.,
                    16.,
                    TEXT,
                    Strong,
                );
                p.left(
                    &format!(
                        "司令部 Lv.{}     控制 {}/31     战役用时 {}",
                        g.levels[0],
                        g.control(),
                        duration(g.time)
                    ),
                    x + 188.,
                    cy + 47.,
                    388.,
                    13.,
                    SOFT,
                    Body,
                );
            } else {
                p.left(
                    if self.new_winter {
                        "空存档   /   冬季救援与港口争夺"
                    } else {
                        "空存档   /   夏季河谷与铁路争夺"
                    },
                    x + 64.,
                    cy + 34.,
                    409.,
                    15.,
                    MUTED,
                    Strong,
                );
            }
            p.button(
                rect(x + w - 130., cy + 14., 115., 42.),
                Slot(i),
                if current {
                    "当前战役"
                } else if game.is_none() {
                    "新建战役"
                } else {
                    "切换战役"
                },
                if current { Active } else { Base },
                14.,
            );
        }
        p.rule(x, y + 369., w);
        p.left(
            if self.save_error.is_some() {
                "写入受阻"
            } else if self.saved {
                "进度已保存"
            } else {
                "自动存档"
            },
            x,
            y + 407.,
            139.,
            15.,
            if self.save_error.is_some() { RED } else { MINT },
            Strong,
        );
        if self.page_count() > 1 {
            self.pager(p, rect(x, y - 18., w, r.h));
        } else {
            p.left(
                "离线最多结算 8 小时，暂停时不计时。",
                x + 137.,
                y + 407.,
                377.,
                13.,
                SOFT,
                Body,
            );
        }
        p.button(
            rect(x + w - 151., y + 385., 151., 47.),
            Save,
            "立即保存",
            Gold,
            15.,
        );
    }
    fn confirm(&self, p: &mut Pen, r: Rect) {
        let q = self.game().quote(self.plan);
        let (x, y, w) = (r.x, r.y, r.w);
        let realtime = self.game().land_plan(self.plan);
        let danger = if realtime {
            q.power < q.defense
        } else {
            self.plan.order.battle()
                && self.game().forecast(self.plan).outcome != Some(ResultKind::Win)
        };
        if overseas(self.plan.dest) {
            self.port_card(p, self.plan.dest - COUNT, rect(x, y, 170., 128.));
        } else {
            p.card(if danger { 8 } else { 5 }, rect(x, y, 170., 128.));
        }
        p.left(
            if realtime {
                "我方战力偏低"
            } else if danger {
                "自动推演不利"
            } else {
                "仓储空间不足"
            },
            x + 192.,
            y + 17.,
            270.,
            19.,
            RED,
            Strong,
        );
        p.left(
            &format!("{}  /  {}", place_name(self.plan.dest), activity(self.plan)),
            x + 192.,
            y + 51.,
            270.,
            15.,
            TEXT,
            Strong,
        );
        p.left(
            &if danger {
                format!("我方 {}  ·  对方 {}", q.power, q.defense)
            } else {
                format!("单种物资上限 {}", self.game().limit())
            },
            x + 192.,
            y + 82.,
            270.,
            14.,
            SOFT,
            Body,
        );
        p.left(
            if realtime {
                "确认出营？可在地图上改道或召回。"
            } else if danger {
                "自动指挥预计战败，阵亡单位不会复活。"
            } else {
                "回港时超出容量的物资将无法入库。"
            },
            x + 192.,
            y + 112.,
            291.,
            14.,
            TEXT,
            Body,
        );
        p.rule(x, y + 161., w);
        p.button(
            rect(x, y + 199., w / 2. - 7., 50.),
            Close,
            "返回调整",
            Base,
            16.,
        );
        p.button(
            rect(x + w / 2. + 7., y + 199., w / 2. - 7., 50.),
            Accept,
            "仍然出征",
            if danger { Danger } else { Gold },
            16.,
        );
    }
    fn warehouse(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let (x, y, w) = (r.x, r.y, r.w);
        let income = g.income();
        for (i, name) in GOODS.iter().enumerate() {
            let row = y + i as f32 * 78.;
            p.frame(rect(x, row, w, 69.), DARK, LINE, 3.);
            p.icon(i, x + 36., row + 34., 46.);
            p.left(name, x + 74., row + 33., 73., 17., TEXT, Strong);
            p.left(
                &format!("{} / {}", g.stores[i], g.limit()),
                x + 154.,
                row + 22.,
                225.,
                16.,
                TEXT,
                Mono,
            );
            p.right(
                &format!("+{} / 分", income[i]),
                x + 463.,
                row + 22.,
                135.,
                14.,
                MINT,
                Strong,
            );
            p.bar(
                rect(x + 154., row + 44., 310., 7.),
                g.stores[i] as f32 / g.limit() as f32,
                GOLD,
            );
            let site = [2, 1, 3, 4][i];
            let verb = if g.places[site].side == Side::Red {
                "争夺"
            } else {
                "前往"
            };
            p.button(
                rect(x + w - 187., row + 14., 170., 42.),
                Jump(site),
                &format!("{}{}   ›", verb, SITES[site].name),
                Base,
                14.,
            );
        }
        p.left(
            "所有产地共享港口仓库，超过容量的产出不再积累。",
            x,
            y + 360.,
            467.,
            14.,
            SOFT,
            Body,
        );
        p.button(
            rect(x + w - 188., y + 332., 188., 52.),
            Building(5),
            "检查仓库容量",
            Gold,
            15.,
        );
    }
    fn guide(&self, p: &mut Pen, r: Rect) {
        let (x, y, w) = (r.x, r.y, r.w);
        let sections = [
            [
                (
                    "框选与加选",
                    "左键拖框或单击选人，Shift 加选，双击选中屏幕内同类，Q 全选。",
                ),
                (
                    "调动部队",
                    "右键地面移动，Shift 右键追加路点。U 推进，K 原地守备，J 回营。",
                ),
                (
                    "占领与掠夺",
                    "右键追击敌军或攻占据点。掠夺队带货回营，占领队原地留守。",
                ),
                (
                    "临场操作",
                    "空格暂停时也能下令。Y 找敌，N 查战况，C 定位部队，P 跟随。",
                ),
                (
                    "快速编组",
                    "选兵后按 Ctrl 和 1 至 4 编组，数字键调回。右键小地图也能下令。",
                ),
                (
                    "保卫母港",
                    "留兵自动守家。工兵救助伤员，运输车运货。基地损伤可消耗木钢抢修。",
                ),
            ],
            [
                (
                    "首批木材",
                    "选松溪林场，点击派遣采集。车队回到铁湾港后才会入库。",
                ),
                (
                    "编队",
                    "按 F 找敌军，掠夺运回物资。阵亡的队员必须从军营重新补充。",
                ),
                (
                    "长途作业",
                    "快速采一批，标准两批，驻留五批。工兵提高产量，卡车扩大载重。",
                ),
                (
                    "经营港区",
                    "点击建筑升级或迁建。建设、科研和整备可同时进行。",
                ),
                (
                    "时间",
                    "战区实时计时，前线接敌时恢复常速。资源按 60 秒计产。",
                ),
                (
                    "离线",
                    "按真实时间结算，最多 8 小时。敌方反攻冻结，暂停时全局冻结。",
                ),
            ],
            [
                (
                    "取胜条件",
                    if self.game().winter {
                        "救援灯台，同时控制赤岩油田、东岸船坞，再占领北境要塞。"
                    } else {
                        "同时控制石桥镇、枫林站，再占领北境要塞。其他任务额外奖励物资。"
                    },
                ),
                (
                    "胜负",
                    "生命归零永久阵亡。敌军能攻占资源点并抢走物资，击败运输队可收回。",
                ),
                (
                    "侦察和掠夺",
                    "侦察降守备 20% 持续 7 分钟，掠夺再降 25% 并消耗敌方库存。",
                ),
                (
                    "占领",
                    if self.game().winter {
                        "冬季每次出征额外消耗 8 燃油。控制白塔灯台后派救援队恢复产量。"
                    } else {
                        "蓝旗据点持续产出。北岭哨所增加 10% 战力，枫林站缩短 15% 行军。"
                    },
                ),
                (
                    "增援",
                    "消耗时间建造工事，守备最多额外加 240。增援部队完工后会回港。",
                ),
                (
                    "失守",
                    "敌军会挑选薄弱据点反攻。及时增援，或在失守后重新出征。",
                ),
            ],
            [
                (
                    "世界地图   Z",
                    "在铁湾港选择外港，滚轮缩放，拖动平移，方向键选港，0 回到全图。",
                ),
                (
                    "首航",
                    "商港用货物换取当地特产，敌港需先夺港。选灰锁可查看前置航线。",
                ),
                (
                    "风向与委托",
                    "风向每 3 分钟更新。出航四分之一后，可选择拖带或消耗燃油加速返航。",
                ),
                (
                    "通航与奖励",
                    "任务成功后开通持续供给。回港才入库，首航送 3 航印，再次通商送 1 枚。",
                ),
                (
                    "船坞   I",
                    "轮机舱提速，货运舱提升载重，信号室使海陆部队开战时有额外气势。",
                ),
                (
                    "沉星要塞",
                    "先打通四条前置航线。解放要塞后，全部海运产量提高 50%。",
                ),
            ],
            [
                (
                    "演习   X",
                    "演习冻结战役。第 3、6、9 轮出现战场事件，双方选择指定战术都能获益。",
                ),
                (
                    "战术   1 / 2 / 3",
                    "突进克牵制，牵制克固守，固守克突进。0 交回自动指挥。",
                ),
                ("鼓舞   4", "每战限一次，下一轮士气 +22，受到伤害降低 35%。"),
                (
                    "特技   5",
                    "每轮获得 1 格气势，成功克制再加 1 格，满 3 格可用。整修只作用于幸存者。",
                ),
                (
                    "单轮   N",
                    "执行到本轮结束就暂停，可以从容下达指令。空格继续，T 切换战斗速度。",
                ),
                (
                    "回看   L / R",
                    "L 查看每轮伤损和士气。战后按 R 回放，用方向键逐轮检查。",
                ),
            ],
            [
                ("空格  /  T", "暂停或继续  /  循环调整到 1、4、12、30 倍速"),
                (
                    "1 至 7",
                    "战区、建设、整备、科研、行军、电报、世界地图（Z）",
                ),
                ("←  →  /  B", "切换地图据点或翻页  /  定位铁湾港"),
                (
                    "滚轮  /  拖动",
                    if cfg!(target_os = "windows") {
                        "滚轮缩放，WASD、中键或 Alt 拖动平移。G 全图，V 小地图，E 边缘滚屏。"
                    } else {
                        "滚轮缩放，WASD、中键或 Option 拖动平移。G 全图，V 小地图，E 边缘滚屏。"
                    },
                ),
                (
                    "Tab  /  回车",
                    "切换焦点并激活。地图上无焦点时，回车发送当前编队。",
                ),
                (
                    "M / R / I / O",
                    if cfg!(target_os = "windows") {
                        "战役目标 / 仓库 / 情报 / 设置。按 Esc 返回，Ctrl+S 保存。"
                    } else {
                        "战役目标 / 仓库 / 情报 / 设置。按 Esc 返回，⌘S 保存。"
                    },
                ),
            ],
        ];
        p.card([0, 11, 6, 4, 8, 10][self.page], rect(x, y, 177., r.h - 58.));
        for (i, (k, v)) in sections[self.page].iter().enumerate() {
            let cy = y + i as f32 * 62.;
            p.left(k, x + 201., cy + 11., w - 200., 15., GOLD, Strong);
            p.left(v, x + 201., cy + 35., w - 200., 13.5, TEXT, Body);
            if i != 5 {
                p.rule(x + 201., cy + 53., w - 201.);
            }
        }
        self.pager(p, r);
    }
    fn victory(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let (x, y, w) = (r.x, r.y, r.w);
        p.card(11, rect(x, y, w, 218.));
        p.wash(rect(x, y + 144., w, 74.), INK, 173);
        p.center(
            "北境要塞已归我方",
            rect(x, y + 150., w, 56.),
            28.,
            GOLD,
            Title,
        );
        p.center(
            "海湾的航道重新开放，敌军停止反攻。你可以继续经营这片土地。",
            rect(x, y + 236., w, 28.),
            15.,
            TEXT,
            Strong,
        );
        let stats = [
            ("胜利用时", duration(g.record.won_at.unwrap_or(g.time))),
            ("占领次数", g.record.captures.to_string()),
            ("成功防守", g.record.defended.to_string()),
            ("运回物资", g.record.delivered.to_string()),
        ];
        for (i, (name, value)) in stats.iter().enumerate() {
            let left = x + i as f32 * w / 4.;
            p.center(value, rect(left, y + 291., w / 4., 40.), 21., MINT, Mono);
            p.center(name, rect(left, y + 333., w / 4., 21.), 14., SOFT, Strong);
        }
        p.rule(x, y + 388., w);
        p.button(
            rect(x + 31., y + 426., 267., 52.),
            Open(Tab::Settings),
            "管理战役存档",
            Base,
            16.,
        );
        p.button(
            rect(x + w - 298., y + 426., 267., 52.),
            Close,
            "继续经营",
            Gold,
            16.,
        );
    }
}

impl Harbor {
    fn intel(&self, p: &mut Pen, r: Rect) {
        let g = self.game();
        let i = self.plan.dest;
        let data = &SITES[i];
        let now = g.time;
        let place = g.places[i];
        let (x, y, w) = (r.x, r.y, r.w);
        p.card(data.card, rect(x, y, 303., 161.));
        let a = x + 327.;
        p.left(data.name, a, y + 17., 224., 24., TEXT, Strong);
        p.right(
            match place.side {
                Side::Red => FLAGS[g.enemy_leader(i)],
                Side::Free => "中立",
                Side::Blue => "铁湾驻军",
            },
            x + w,
            y + 17.,
            130.,
            15.,
            side_color(place.side),
            Strong,
        );
        p.left(
            if i == FORT && g.winter {
                "运抵灯台补给，控制油田和船坞后夺取要塞"
            } else {
                data.detail
            },
            a,
            y + 56.,
            380.,
            14.,
            SOFT,
            Body,
        );
        if place.side != Side::Blue {
            let id = g.enemy_leader(i);
            let face = rect(x + 9., y + 83., 66., 66.);
            p.frame(face.inset(-2.), INK, RED, 2.);
            p.image(face, &p.art.rivals[id]);
            let tag = rect(x + 76., y + 117., 195., 32.);
            p.frame(tag, DARK, LINE, 3.);
            p.center(
                &format!("{}   ·   {}", FLAGS[id], ADVERSARIES[id]),
                tag,
                14.,
                TEXT,
                Strong,
            );
        }
        let war = self.war();
        p.right(
            &format!(
                "耐久 {} / {}",
                war.wall(g, i).div_ceil(100),
                iron_harbor::field::War::max_wall(g, i).div_ceil(100)
            ),
            x + w,
            y + 111.,
            236.,
            13.,
            TEXT,
            Strong,
        );
        p.rule(a, y + 80., w - 327.);
        p.left("守备", a, y + 111., 77., 14., SOFT, Strong);
        p.left(
            &g.defense(i).to_string(),
            a + 71.,
            y + 111.,
            131.,
            20.,
            GOLD,
            Mono,
        );
        p.left("占领产出 / 分", a, y + 146., 127., 14., SOFT, Strong);
        let prod = if g.winter && !g.rescued {
            data.rate.map(|v| v * 4 / 5)
        } else {
            data.rate
        };
        p.costs(prod, [u32::MAX; 4], a + 127., y + 145., w - 451.);
        let surveyed = place.surveyed_to.saturating_sub(now);
        let empty = place.depleted_to.saturating_sub(now);
        let info = if place.side == Side::Blue {
            format!(
                "驻防工事  +{} / 240     电台守备  +{}",
                place.guard,
                g.levels[11] * 45
            )
        } else {
            format!(
                "侦察效果   {}     掠夺效果   {}",
                if surveyed > 0 {
                    duration(surveyed)
                } else {
                    "未生效".into()
                },
                if empty > 0 {
                    duration(empty)
                } else {
                    "未生效".into()
                }
            )
        };
        p.frame(rect(x, y + 183., w, 49.), DARK, LINE, 4.);
        p.icon(14, x + 25., y + 207., 30.);
        p.left(&info, x + 55., y + 207., w - 72., 14., MINT, Strong);
        p.left("敌军动态", x, y + 269., 161., 16., RED, Strong);
        let summary = if g.owns(FORT) {
            "要塞已被夺取，反攻停止".to_owned()
        } else if let Some(unit) = war.threat() {
            let target = unit.duty.site().unwrap_or(HOME);
            format!(
                "{}   ·   {}{}     /    敌军 {} 人车   ·   库存 {}",
                SITES[unit.origin].name,
                unit.duty.name(),
                SITES[target].name,
                war.red_count(),
                war.enemy_stock
            )
        } else {
            format!(
                "敌方库存 {}    /    距下一次集结 {}",
                war.enemy_stock,
                duration(war.seconds(war.next_wave))
            )
        };
        p.left(&summary, x + 144., y + 269., w - 144., 14., TEXT, Strong);
        p.left(
            "掠夺会削减敌军库存和当地守备。耐久耗尽后仍要排除敌军，才能完成占领。",
            x,
            y + 306.,
            w,
            14.,
            SOFT,
            Body,
        );
        p.rule(x, y + 337., w);
        p.button(
            rect(x, y + 370., 211., 49.),
            Open(Tab::Orders),
            "查看行军队列",
            Base,
            15.,
        );
        p.button(
            rect(x + w - 229., y + 370., 229., 49.),
            Close,
            "返回编队",
            Gold,
            16.,
        );
    }
}
