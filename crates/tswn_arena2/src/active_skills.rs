//! 原版主动技能在2.0中的独立分派；MP/SP分支不进入这里。
use crate::{
    PositiveEffects,
    battle::{Battle, Member},
    damage::{DamageCause, DamageType},
    runner::Event,
    skills,
    status::NegativeEffects,
};
impl Battle {
    pub fn cast_skill(&mut self, a: usize, t: usize, id: usize, events: &mut Vec<Event>) -> Result<(), String> {
        if self.weather() == Some(crate::weather::WeatherKind::Downpour) {
            return Err("暴雨期间无法发动技能".into());
        }
        if !skills::is_active(id) || self.members[a].character.skills.level(id).unwrap_or(0) == 0 {
            return Err("尚未学会此主动技能".into());
        }
        if !self.skill_targets(a, id).contains(&t) {
            return Err("技能目标不合法".into());
        }
        if id >= skills::TRAP {
            return self.cast_new_skill(a, t, id, events);
        }
        self.announce(a, t, id, events);
        let charged = self.members[a].character.is_charged();
        match id {
            0 => {
                if self.strike(a, t, id, DamageType::Spell, 1.35, events)? > 0 && self.members[t].character.hp > 0 {
                    self.members[t].character.negative.burn_turns = 2;
                    self.note(a, t, "魔力暂时降低", events);
                }
            }
            1 => {
                if self.strike(a, t, id, DamageType::Spell, 0.7, events)? > 0 && self.members[t].character.hp > 0 {
                    let was = self.members[t].character.frozen_turns;
                    self.members[t].character.frozen_turns = was.max(if charged { 2 } else { 1 });
                    if was == 0 {
                        self.note(a, t, "进入冰冻状态", events);
                    }
                }
            }
            2 => {
                let count = 3 + (self.action_rng.byte() & 3) as usize;
                for hit in 0..count {
                    if self.members[t].character.hp <= 0 || self.members[a].character.hp <= 0 {
                        break;
                    }
                    let power = self.power(a, DamageType::Spell) * 0.33;
                    if self.strike_power(a, t, Some(id), DamageType::Spell, power, 100 - hit as i32 * 10, false, events)? == 0 {
                        break;
                    }
                }
            }
            3 => {
                let mut pool = self.candidates(a, false, true);
                let mut targets = Vec::new();
                let count = 4 + usize::from(self.action_rng.byte() & 1);
                while !pool.is_empty() && targets.len() < count {
                    let i = self.action_rng.range_wide(pool.len());
                    targets.push(pool.remove(i));
                }
                let scale = 2.0 / (targets.len() as f64 + 0.6);
                for target in targets {
                    self.strike(a, target, id, DamageType::Spell, scale, events)?;
                }
            }
            4 => {
                let amount = self.strike(a, t, id, DamageType::Spell, 1.1, events)?;
                self.heal(a, a, (amount + 2) / 3, events);
            }
            5 => {
                let amount = self.strike(a, t, id, DamageType::Spell, 1.0, events)?;
                if amount > 0 && self.members[t].character.hp > 0 {
                    let n = &mut self.members[t].character.negative;
                    n.poison = n.poison.max((amount + 4) / 5);
                    n.poison_turns = n.poison_turns.saturating_add(4);
                    n.poison_owner = Some(a);
                    self.note(a, t, "进入中毒状态", events);
                }
            }
            6 => {
                let mut pool = self.candidates(a, false, true);
                let mut targets = Vec::new();
                while !pool.is_empty() && targets.len() < 3 {
                    let i = self.action_rng.range_wide(pool.len());
                    targets.push(pool.remove(i));
                }
                let rounds = 2 + usize::from(self.action_rng.byte() & 1);
                for repeat in 0..rounds {
                    for &target in &targets {
                        if self.members[a].character.hp <= 0 {
                            break;
                        }
                        if self.members[target].character.hp > 0 {
                            self.strike(a, target, id, DamageType::Physical, 0.44 - 0.08 * repeat as f64, events)?;
                        }
                    }
                }
            }
            7 => {
                let mut power = 0.0f64;
                for scale in [1.1, 1.15, 1.2] {
                    power = power.max(self.power(a, DamageType::Physical) * scale);
                }
                self.strike_power(a, t, Some(id), DamageType::Physical, power, 0, false, events)?;
            }
            8 => {
                let c = &self.members[a].character;
                let target = &self.members[t].character;
                let chance = (c.stat(6) + (360 - target.hp) / 3).max(0);
                let miss = !self.skill_can_hit(a, t, id)?
                    || (!charged && crate::combat::dodged(chance, target.stat(5) + target.stat(3), &mut self.action_rng));
                if miss {
                    self.missed(a, t, events);
                } else {
                    let c = &self.members[a].character;
                    let target = &self.members[t].character;
                    let percent = if charged {
                        c.stat(4) + 50
                    } else {
                        (c.stat(4) - target.stat(5) / 2) / 2 + 55
                    }
                    .clamp(0, 99);
                    let remaining = (f64::from(target.hp) * f64::from(100 - percent) / 100.0).ceil() as i32;
                    let amount = target.hp - remaining;
                    self.inflict(a, t, amount, DamageType::Spell, DamageCause::Skill(id), events)?;
                    // 瘟疫吸取少量生命，避免百分比伤害在临界点直接变成两击必杀。
                    self.heal(a, a, amount / 2, events);
                }
            }
            9 => {
                let c = &self.members[a].character;
                let target = &self.members[t].character;
                let miss = !self.skill_can_hit(a, t, id)?
                    || (!charged
                        && crate::combat::dodged(
                            c.stat(4),
                            target.stat(5) + target.stat(1) + target.stat(3),
                            &mut self.action_rng,
                        ));
                self.decay_skill(a, id, 2, 3);
                if miss {
                    self.missed(a, t, events);
                } else {
                    let own = self.members[a].character.hp;
                    let other = self.members[t].character.hp;
                    self.members[a].character.hp = other.min(self.members[a].character.attrs[8] as i32);
                    if other > own {
                        self.inflict(a, t, other - own, DamageType::Spell, DamageCause::Skill(id), events)?;
                    } else {
                        self.members[t].character.hp = own;
                    }
                    self.note(a, t, "与施法者交换了HP", events);
                }
            }
            10 => {
                if self.strike(a, t, id, DamageType::Spell, 0.95, events)? > 0 && self.members[t].character.hp > 0 {
                    self.members[t].character.negative.berserk_turns = self.members[t]
                        .character
                        .negative
                        .berserk_turns
                        .saturating_add(if charged { 2 } else { 1 });
                    self.note(a, t, "进入狂暴状态", events);
                }
            }
            11 | 13 => {
                let c = &self.members[a].character;
                let target = &self.members[t].character;
                let magic = if id == 11 { c.stat(4) / 3 } else { c.stat(4) };
                if !self.skill_can_hit(a, t, id)?
                    || crate::combat::dodged(magic, target.stat(3) + target.stat(5), &mut self.action_rng)
                    || (id == 11 && (self.action_rng.byte() & 1) == 0)
                {
                    self.missed(a, t, events);
                } else if id == 11 {
                    let team = self.effective_team(a);
                    let n = &mut self.members[t].character.negative;
                    n.charm_team = Some(team);
                    n.charm_turns = n.charm_turns.saturating_add(1);
                    self.members[a].character.charm_cooldown = 4;
                    self.note(a, t, "进入魅惑状态", events);
                } else {
                    self.members[t].character.negative.slow_turns =
                        self.members[t].character.negative.slow_turns.saturating_add(if charged { 5 } else { 3 });
                    self.note(a, t, "进入迟缓状态", events);
                }
            }
            12 => {
                let c = &mut self.members[t].character;
                let base = c.stat(2) + 160;
                c.positive.haste_bonus = base * if charged { 4 } else { 2 };
                c.positive.haste_turns = if c.positive.haste_turns == 0 {
                    if charged { 4 } else { 2 }
                } else {
                    c.positive.haste_turns.saturating_add(if charged { 3 } else { 1 })
                };
                self.note(a, t, "进入疾走状态", events);
            }
            14 => {
                if self.strike(a, t, id, DamageType::Spell, 1.0, events)? > 0 && self.members[t].character.hp > 0 {
                    let extra = if self.members[t].character.is_charged() { 10 } else { 0 };
                    let n = &mut self.members[t].character.negative;
                    n.curse_chance = if n.curse_chance == 0 {
                        60 + extra
                    } else {
                        n.curse_chance.saturating_add(13 + extra)
                    };
                    n.curse_multiplier = n.curse_multiplier.max(2);
                    self.note(a, t, "进入诅咒状态", events);
                }
            }
            15 => {
                let heal = (self.power(a, DamageType::Spell) / 60.0).ceil() as i32;
                self.heal(a, t, heal.max(1), events);
                self.members[t].character.clear_negative();
                self.note(a, t, "负面状态已解除", events);
                let level = self.members[a].character.skills.level(id).unwrap();
                if level > 8 {
                    self.members[a].character.skills.set_level(id, level - 1);
                }
            }
            16 => {
                let heal = (self.power(a, DamageType::Spell) / 60.0).ceil() as i32;
                self.members[t].character.hp = heal.clamp(1, self.members[t].character.attrs[8] as i32);
                self.members[t].character.clear_negative();
                self.note(a, t, "复活了", events);
                self.decay_skill(a, id, 1, 2);
            }
            17 => {
                let r = self.purify_with_events(a, t, events)?;
                if r.dispelled {
                    self.note(a, t, "的增益被驱散", events);
                }
            }
            18 => {
                let magic = self.members[a].character.stat(4);
                let p = &mut self.members[a].character.positive;
                p.iron = 90 + magic + if charged { 200 + magic * 3 } else { 0 };
                p.iron_turns = if charged { 5 } else { 2 };
                self.note(a, a, "防御力大幅上升", events);
            }
            19 => {
                self.members[a].character.positive.charge = true;
                self.members[a].character.positive.charge_turns = 1;
                self.note(a, a, "开始蓄力", events);
            }
            20 => {
                self.members[a].character.positive.accumulate = true;
                self.note(a, a, "攻击力上升", events);
            }
            21 => {
                self.members[a].character.pending_backstab = Some(t);
                self.note(a, a, "进入潜行状态，准备背刺", events);
            }
            22..=24 => {
                self.spawn_skill(a, id, events)?;
            }
            35 => {
                self.sacrifice_with_events(a, t, events)?;
            }
            _ => return Err("该槽不是可执行的主动技能".into()),
        }
        Ok(())
    }
    pub fn decay_skill(&mut self, actor: usize, id: usize, numerator: u32, denominator: u32) {
        let level = self.members[actor].character.skills.level(id).unwrap_or(0);
        self.members[actor]
            .character
            .skills
            .set_level(id, level.saturating_mul(numerator).div_ceil(denominator));
    }
    /// 召唤物拥有独立身份和状态，分身继承技能并衰减，幻影不以存活独自支撑终局。
    ///
    /// 属性口径对齐原版 `build_plain_score_minion_blueprint`：
    /// 使魔按 `{根名}?summon` 重新派生，HP/3 且攻魔归零、防抗继承主人；
    /// 幻影按 `{根名}?shadow` 派生且 HP 折半；分身从衰减后的主人复制，
    /// 前七维按 0.78 向上取整、HP 取半。
    pub fn spawn_skill(&mut self, a: usize, id: usize, events: &mut Vec<Event>) -> Result<(), String> {
        if self.members.len() >= 1024 {
            return Err("场上实体数量已达上限".into());
        }
        let index = self.members.len();
        let team = self.members[a].character.team.clone();
        let base = self.minion_base_name(a);
        let mut child = match id {
            22 => {
                let mut child = crate::Character::from_minion_name(&format!("{base}?summon@{team}"))?;
                let owner = &self.members[a].character;
                // 原版继承的是主人未装备时的防御/抗性基值，武器加成不带入召唤物。
                let unarmed = owner.weapon.as_ref().map(|weapon| weapon.base_attrs);
                let owner_def = unarmed.map_or(owner.attrs[1], |attrs| attrs[1]);
                let owner_res = unarmed.map_or(owner.attrs[5], |attrs| attrs[5]);
                child.attrs[0] = 0;
                child.attrs[1] = owner_def;
                child.attrs[4] = 0;
                child.attrs[5] = owner_res;
                child.attrs[8] = (child.attrs[8].saturating_mul(2) / 7).max(1);
                child.hp = child.attrs[8] as i32;
                // 原版使魔只保留固定的火球/爆炸槽，2.0 没有对应内建技能。
                for skill in 0..skills::SKILL_CAPACITY {
                    child.skills.set_level(skill, 0);
                }
                child
            }
            23 => {
                let charge = self.members[a].character.is_charged();
                let level = self.members[a].character.skills.level(id).unwrap_or(1);
                let decay = (u32::from(self.action_rng.byte() & 63) + 64) * level;
                let next = decay.div_ceil(128).max(1);
                let owner_hp = self.members[a].character.hp;
                let owner_max_hp = self.members[a].character.attrs[8];
                self.members[a].character.skills.set_level(id, next);
                if !charge {
                    decay_clone_owner(&mut self.members[a].character);
                }
                let mut child = self.members[a].character.clone();
                child.skills.set_level(id, (f64::from(next).sqrt().ceil() as u32).max(1));
                // 2.0 平衡：本体照原版承受衰减，分身保留发动前的体力上限与当前体力。
                child.attrs[8] = owner_max_hp.max(1);
                child.hp = owner_hp.clamp(1, child.attrs[8] as i32);
                child
            }
            _ => {
                let mut child = crate::Character::from_minion_name(&format!("{base}?shadow@{team}"))?;
                child.attrs[8] /= 2;
                child.hp = child.attrs[8] as i32;
                for skill in 0..skills::SKILL_CAPACITY {
                    child.skills.set_level(skill, 0);
                }
                self.decay_skill(a, id, 1, 3);
                child
            }
        };
        child.name = format!("{}?{}", child.name, index);
        child.raw = format!("{}@{}", child.name, child.team);
        if let Some(weapon) = &child.weapon {
            child.raw.push('+');
            child.raw.push_str(&weapon.name);
        }
        child.momentum = child.attrs[7] as u8;
        child.positive = PositiveEffects::default();
        child.negative = NegativeEffects::default();
        child.pending_backstab = None;
        child.frozen_turns = 0;
        child.piercing_hits = 0;
        child.counter_round = None;
        child.charm_cooldown = 0;
        child.assault_heals.clear();
        self.members.push(Member {
            team_index: self.effective_team(a),
            character: child,
            owner_id: Some(a),
            // 使魔与幻影只存在三次自身行动；分身不设时限。
            ttl: match id { 22 | 24 => Some(2), _ => None },
            minion_kind: Some(
                match id {
                    22 => "summon",
                    23 => "clone",
                    _ => "phantom",
                }
                .into(),
            ),
        });
        self.note(a, index, "加入战斗", events);
        Ok(())
    }

    /// 召唤名以根角色身份为基底：剥掉本层展示用的 `?<下标>`，保留祖先的召唤后缀。
    fn minion_base_name(&self, a: usize) -> String {
        let name = &self.members[a].character.name;
        if self.members[a].minion_kind.is_none() {
            return name.clone();
        }
        let suffix = format!("?{a}");
        name.strip_suffix(&suffix).unwrap_or(name).to_owned()
    }
}

/// 原版 `CloneBuildData::decay_owner`：无武器前七维按 0.78 向上取整、HP 取半，
/// 武器加成不衰减（分身随后叠回完整武器值）。
const CLONE_ATTR_DECAY: f64 = 0.779_999_971_389_770_5;

fn decay_clone_owner(character: &mut crate::Character) {
    let unarmed = character.weapon.as_ref().map(|weapon| weapon.base_attrs);
    for index in 0..7 {
        let base = unarmed.map_or(character.attrs[index], |attrs| attrs[index]);
        let decayed = ((f64::from(base)) * CLONE_ATTR_DECAY).ceil() as u32;
        let bonus = character.attrs[index] as i32 - base as i32;
        character.attrs[index] = (decayed as i32 + bonus).max(1) as u32;
        if let Some(weapon) = &mut character.weapon {
            weapon.base_attrs[index] = decayed.max(1);
        }
    }
    let base_hp = unarmed.map_or(character.attrs[8], |attrs| attrs[8]);
    let decayed_hp = ((f64::from(base_hp)) * 0.5).ceil() as u32;
    let hp_bonus = character.attrs[8] as i32 - base_hp as i32;
    character.attrs[8] = (decayed_hp as i32 + hp_bonus).max(1) as u32;
    if let Some(weapon) = &mut character.weapon {
        weapon.base_attrs[8] = decayed_hp.max(1);
    }
    character.hp = (((f64::from(character.hp)) * 0.5).ceil() as i32)
        .clamp(1, character.attrs[8] as i32);
    if let Some(weapon) = &mut character.weapon {
        weapon.refresh_delta(&character.attrs);
    }
}
