//! 42号偏转护盾：开启期间减免伤害并累积，结束时向1～5名敌人平均释放。
use crate::{
    battle::Battle,
    damage::{DamageCause, DamageType},
    runner::Event,
    skills,
};
impl Battle {
    pub(crate) fn clear_armor(&mut self, holder: usize) {
        let p = &mut self.members[holder].character.positive;
        p.armor_turns = 0;
        p.armor_charged = false;
        p.armor_accumulated = 0;
    }
    /// 结束时把累积伤害按1倍或蓄力4倍平均释放给1～5名存活敌人。
    pub(crate) fn release_armor(&mut self, holder: usize, events: &mut Vec<Event>) -> Result<(), String> {
        let (charged, total) = {
            let p = &self.members[holder].character.positive;
            (p.armor_charged, p.armor_accumulated)
        };
        self.clear_armor(holder);
        if self.members[holder].character.hp <= 0 {
            return Ok(());
        }
        self.skill_note(holder, holder, skills::ARMOR, "使用能量释放，从防护中解除", "偏转护盾", events);
        if total <= 0 {
            return Ok(());
        }
        let mut pool = self.candidates(holder, false, true);
        if pool.is_empty() {
            return Ok(());
        }
        let count = (self.action_rng.range(5) + 1).min(pool.len());
        let multiplier = if charged { 4 } else { 1 };
        let per = total.saturating_mul(multiplier) / count as i32;
        for _ in 0..count {
            if self.members[holder].character.hp <= 0 {
                break;
            }
            let index = self.action_rng.range_wide(pool.len());
            let target = pool.remove(index);
            self.inflict(holder, target, per, DamageType::Physical, DamageCause::Armor, events)?;
        }
        Ok(())
    }
}
