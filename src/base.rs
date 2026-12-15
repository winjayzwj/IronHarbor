use crate::{
    draw::*,
    ui::{Action::*, Harbor},
};
use Button::*;
use Face::*;
use iron_harbor::world::*;

impl Harbor {
    pub fn base_view(&self, p: &mut Pen) {
        let l = self.layout;
        let m = l.map;
        let g = self.game();
        let picked = self.building;
        let base = m.y + m.h;
        let x = m.w + 18.;
        let w = l.side - 36.;
        let y = m.y;
        p.fill(rect(m.w, m.y, l.side, m.h), PANEL);
        p.fill(rect(m.w, m.y, 3., m.h), INK);
        let item = &PROJECTS[picked];
        let level = g.levels[picked];
        let hero = (m.h * 0.26).min(193.);
        p.card(item.art, rect(m.w + 3., y, l.side - 3., hero));
        p.fill(rect(m.w + 3., y + hero, l.side - 3., 2.), 0xb99253);
        let y = y + hero + 32.;
        p.left(item.name, x, y, w - 116., 23., TEXT, Strong);
        p.right(
            &format!("Lv.{} / {}", level, item.max),
            x + w,
            y,
            111.,
            15.,
            GOLD,
            Mono,
        );
        p.left(item.detail, x, y + 34., w, 13.5, SOFT, Strong);
        let gap = 6.;
        let part = (w + gap) / item.max as f32;
        for j in 0..item.max {
            p.fill(
                rect(x + j as f32 * part, y + 59., part - gap, 6.),
                if j < level { GOLD } else { LINE },
            );
        }
        let value = match picked {
            0 => format!("行军队列   {} 支", g.lanes()),
            1..=4 => format!(
                "{}总产量   +{} / 分",
                GOODS[picked - 1],
                g.income()[picked - 1]
            ),
            5 => format!("单项容量   {}", g.limit()),
            _ => format!("驻军编制   {} / {}", g.enlisted(), g.bunks()),
        };
        p.frame(rect(x, y + 87., w, 46.), DARK, LINE, 3.);
        p.center(&value, rect(x, y + 87., w, 46.), 15., MINT, Strong);
        if level < item.max {
            p.left("升级消耗", x, y + 172., 125., 15., TEXT, Strong);
            p.right(
                &duration(g.project_time(picked) as u64),
                x + w,
                y + 172.,
                113.,
                15.,
                SOFT,
                Mono,
            );
            p.costs(g.project_cost(picked), g.stores, x, y + 209., w);
        } else {
            p.center(
                "建筑已达最高等级",
                rect(x, y + 164., w, 37.),
                15.,
                GOLD,
                Strong,
            );
        }
        if picked != 0 {
            p.button(
                rect(x + w - 108., base - 209., 108., 32.),
                Relocate,
                if self.relocating {
                    "取消迁建"
                } else {
                    "迁建位置"
                },
                if self.relocating { Active } else { Base },
                13.,
            );
        }
        p.rule(x, base - 173., w);
        if let Some(job) = g.jobs[0] {
            p.left(
                &format!("正在升级{}", PROJECTS[job.item].name),
                x,
                base - 142.,
                180.,
                14.,
                MINT,
                Strong,
            );
            p.right(
                &duration(job.end - g.time),
                x + w,
                base - 142.,
                100.,
                14.,
                TEXT,
                Mono,
            );
            p.bar(rect(x, base - 121., w, 7.), job.progress(self.time()), MINT);
        } else {
            p.left("建设队列空闲", x, base - 140., w, 14., SOFT, Strong);
        }
        let why = g.project_issue(picked);
        let locked = level < item.max && picked > 0 && level > g.levels[0] && g.jobs[0].is_none();
        if locked {
            p.button(
                rect(x, base - 68., w, 51.),
                Building(0),
                "先升级司令部   ›",
                Base,
                16.,
            );
        } else {
            let label = format!("升级至 Lv.{}", level + 1);
            p.button(
                rect(x, base - 68., w, 51.),
                Start(picked),
                why.unwrap_or(&label),
                if why.is_some() { Disabled } else { Gold },
                16.,
            );
        }
    }
}
