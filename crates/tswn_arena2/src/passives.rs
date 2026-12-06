//! 25～34号被动在2.0中的独立结算；主动抽选与MP/SP不进入这里。
use crate::{
    PositiveEffects,
    battle::{Battle, Member},
    damage::{DamageCause, DamageType},
    runner::Event,
    skills,
    status::NegativeEffects,
};
impl Battle {
    /// 防御：受击后按熟练度概率把本次伤害减半。
    pub(crate) fn passive_defend(
        &mut self,
        target: usize,
        amount: i32,
        cause: DamageCause,
        events: &mut Vec<Event>,
    ) -> i32 {
        if !matches!(
            cause,
            DamageCause::BasicAttack
                | DamageCause::Skill(_)
                | DamageCause::Counter
                | DamageCause::Reflection
                | DamageCause::Guard
                | DamageCause::Armor
        ) {
            return amount;
        }
        let level = self.members[target].character.skills.level(skills::DEFEND).unwrap_or(0);
        if level == 0 || u32::from(self.action_rng.byte()) >= level {
            return amount;
        }
        self.skill_note(target, target, skills::DEFEND, "发动防御", "防御", events);
        amount / 2
    }
    /// 守护：每次行动后重新选择一名非召唤物队友作为保护对象。
    pub(crate) fn refresh_protect(&mut self, actor: usize) {
        let level = self.members[actor].character.skills.level(skills::PROTECT).unwrap_or(0);
        if level == 0 || self.members[actor].character.hp <= 0 {
            return;
        }
        let team = self.effective_team(actor);
        let pool: Vec<usize> = self
            .members
            .iter()
            .enumerate()
            .filter_map(|(id, member)| {
                (id != actor
                    && member.character.hp > 0
                    && member.minion_kind.is_none()
                    && self.effective_team(id) == team)
                    .then_some(id)
            })
            .collect();
        let target = self.pick(&pool);
        self.members[actor].character.positive.protect_target = target;
    }
    fn protector_of(&self, target: usize) -> Option<(usize, u32)> {
        let team = self.effective_team(target);
        self.members.iter().enumerate().find_map(|(id, member)| {
            if id == target
                || member.character.hp <= 0
                || member.character.positive.protect_target != Some(target)
                || self.effective_team(id) != team
            {
                return None;
            }
            let level = member.character.skills.level(skills::PROTECT).unwrap_or(0);
            (level > 0).then_some((id, level))
        })
    }
    /// 守护触发：原目标免伤，保护者按自身防御承受半段攻击威力。
    pub(crate) fn try_guard(
        &mut self,
        actor: usize,
        target: usize,
        kind: DamageType,
        power: f64,
        events: &mut Vec<Event>,
    ) -> Result<bool, String> {
        let Some((protector, level)) = self.protector_of(target) else {
            return Ok(false);
        };
        if u32::from(self.action_rng.byte() & 127) >= level {
            return Ok(false);
        }
        self.refresh_protect(protector);
        let defense = self.members[protector].character.stat(if kind == DamageType::Spell { 5 } else { 1 }) + 64;
        let amount = (power * 0.35 / f64::from(defense.max(1))).ceil().clamp(0.0, f64::from(i32::MAX)) as i32;
        let protected = self.members[target].character.raw.clone();
        self.skill_note(protector, protector, skills::PROTECT, &format!("守护了{protected}"), "守护", events);
        self.inflict(actor, protector, amount, kind, DamageCause::Guard, events)?;
        Ok(true)
    }
    /// 伤害反弹：按等级与一半概率把不超过攻击威力的反弹打回攻击者。
    pub(crate) fn try_reflect(
        &mut self,
        actor: usize,
        target: usize,
        cause: DamageCause,
        kind: DamageType,
        power: f64,
        events: &mut Vec<Event>,
    ) -> Result<bool, String> {
        if !matches!(
            cause,
            DamageCause::BasicAttack | DamageCause::Skill(_) | DamageCause::Counter
        ) {
            return Ok(false);
        }
        let level = self.members[target].character.skills.level(skills::REFLECT).unwrap_or(0);
        if level == 0
            || u32::from(self.action_rng.byte()) >= level
            || self.action_rng.byte() >= 128
        {
            return Ok(false);
        }
        let reflected = (self.power(target, kind) * 0.5).min(power);
        self.skill_note(target, target, skills::REFLECT, "使用伤害反弹", "伤害反弹", events);
        self.strike_with_cause(target, actor, DamageCause::Reflection, kind, reflected, 0, false, events)?;
        Ok(true)
    }
    /// 护身符：致命伤后按等级概率以1～12点体力复活。
    pub(crate) fn try_reraise(&mut self, target: usize) -> Option<i32> {
        let level = self.members[target].character.skills.level(skills::RERAISE).unwrap_or(0);
        let chance = level.saturating_mul(3) / 4;
        if level == 0 || u32::from(self.action_rng.byte() & 127) >= chance {
            return None;
        }
        let hp = i32::from(self.action_rng.byte() % 12) + 1;
        self.members[target].character.hp = hp;
        Some(hp)
    }
    /// 受伤后的被动：隐匿先于垂死结算，与受伤反应入口保持同一顺序。
    pub(crate) fn post_damage_passives(&mut self, target: usize, events: &mut Vec<Event>) {
        self.try_hide(target, events);
        self.try_dying(target, events);
    }
    fn try_hide(&mut self, target: usize, events: &mut Vec<Event>) {
        let (level, hp, bonus) = {
            let c = &self.members[target].character;
            (c.skills.level(skills::HIDE).unwrap_or(0), c.hp, c.positive.hide_bonus)
        };
        if level == 0 || hp <= 0 || bonus > 0 {
            return;
        }
        if u32::from(self.action_rng.byte() & 63) >= level {
            return;
        }
        self.members[target].character.positive.hide_bonus = level.saturating_sub(63) as i32 * 2;
        self.skill_note(target, target, skills::HIDE, "发动隐匿", "隐匿", events);
    }
    fn try_dying(&mut self, target: usize, events: &mut Vec<Event>) {
        let (level, hp, active) = {
            let c = &self.members[target].character;
            (c.skills.level(skills::DYING).unwrap_or(0), c.hp, c.positive.dying)
        };
        if level == 0 || active || hp <= 0 {
            return;
        }
        let threshold = 16 + level.saturating_sub(63) as i32;
        if hp >= threshold + i32::from(self.action_rng.byte() & 63) {
            return;
        }
        if u32::from(self.action_rng.byte() & 63) >= level {
            return;
        }
        self.members[target].character.positive.dying = true;
        self.skill_note(target, target, skills::DYING, "做出垂死抗争", "垂死", events);
        self.skill_note(target, target, skills::DYING, "所有属性上升", "垂死", events);
    }
    /// 击杀被动：吞噬优先消费目标，否则尝试把目标转化为亡灵。
    pub(crate) fn kill_passives(&mut self, actor: usize, target: usize, events: &mut Vec<Event>) -> Result<(), String> {
        if actor == target
            || self.members[actor].character.hp <= 0
            || self.members[target].minion_kind.is_some()
        {
            return Ok(());
        }
        let merge = self.members[actor].character.skills.level(skills::MERGE).unwrap_or(0);
        if merge > 0 && u32::from(self.action_rng.byte() & 63) < merge {
            self.merge_target(actor, target, events);
            return Ok(());
        }
        let zombie = self.members[actor].character.skills.level(skills::ZOMBIE).unwrap_or(0);
        if zombie > 0 && u32::from(self.action_rng.byte() & 63) < zombie {
            self.zombify(actor, target, events)?;
        }
        Ok(())
    }
    /// 吞噬按原版只取更高的八围与技能熟练度，不叠加数值。
    fn merge_target(&mut self, actor: usize, target: usize, events: &mut Vec<Event>) {
        let raw = self.members[target].character.raw.clone();
        let other_attrs = self.members[target].character.attrs;
        let other_levels = self.members[target].character.skills.levels().to_vec();
        let c = &mut self.members[actor].character;
        for (attr, value) in c.attrs.iter_mut().zip(other_attrs) {
            *attr = (*attr).max(value);
        }
        c.hp = (c.hp + c.attrs[8] as i32 * 3 / 4).min(c.attrs[8] as i32);
        for (id, level) in other_levels.into_iter().enumerate() {
            if level > c.skills.level(id).unwrap_or(0) {
                c.skills.set_level(id, level);
            }
        }
        self.skill_note(actor, actor, skills::MERGE, &format!("吞噬了{raw}"), "吞噬", events);
        self.note(actor, actor, "属性上升", events);
    }
    /// 亡灵复活把被击杀者以半属性转成受控亡灵，独立身份供终局判定。
    fn zombify(&mut self, actor: usize, target: usize, events: &mut Vec<Event>) -> Result<(), String> {
        if self.members.len() >= 1024 {
            return Err("场上实体数量已达上限".into());
        }
        let mut child = self.members[target].character.clone();
        let team = self.effective_team(actor);
        let index = self.members.len();
        child.name = format!("{}?{}", child.name, index);
        child.raw = format!("{}@{}", child.name, child.team);
        if let Some(weapon) = &child.weapon {
            child.raw.push('+');
            child.raw.push_str(&weapon.name);
        }
        child.positive = PositiveEffects::default();
        child.negative = NegativeEffects::default();
        child.pending_backstab = None;
        child.frozen_turns = 0;
        child.piercing_hits = 0;
        child.counter_round = None;
        child.charm_cooldown = 0;
        child.assault_heals.clear();
        child.scale_combat_attrs(4, 5);
        child.scale_max_hp(4, 5);
        child.hp = child.attrs[8] as i32;
        self.members.push(Member {
            team_index: team,
            character: child,
            owner_id: Some(actor),
            minion_kind: Some("zombie".into()),
            ttl: None,
        });
        self.skill_note(actor, index, skills::ZOMBIE, "召唤亡灵", "亡灵", events);
        self.note(actor, index, "加入战斗", events);
        Ok(())
    }
}
