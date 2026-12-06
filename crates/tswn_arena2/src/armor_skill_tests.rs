//! 42号偏转护盾的减伤、累积、释放与净化结算测试。
use crate::{
    battle::Battle,
    damage::{DamageCause, DamageType},
    skills,
};
fn arena(seed: u32, raw: &str) -> Battle {
    let mut b = Battle::from_raw(raw, &seed.to_string(), 1000).unwrap();
    b.weather_plan.periods.clear();
    for m in &mut b.members {
        for id in 0..skills::SKILL_CAPACITY {
            m.character.skills.set_level(id, 0);
        }
        m.character.positive = Default::default();
        m.character.negative = Default::default();
        m.character.hp = 100000;
        m.character.attrs[8] = 100000;
    }
    b
}
fn index(b: &Battle, name: &str) -> usize {
    b.members.iter().position(|m| m.character.name == name).unwrap()
}
fn cast(b: &mut Battle, holder: usize) {
    let mut events = Vec::new();
    b.cast_skill(holder, holder, skills::ARMOR, &mut events).unwrap();
    assert!(events.iter().any(|e| e.text.ends_with("使用偏转护盾，进入充能状态")));
}
#[test]
fn armor_halves_hostile_damage_and_accumulates_it() {
    let mut b = arena(1, "holder\n\nfoe");
    let h = index(&b, "holder");
    let f = index(&b, "foe");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    cast(&mut b, h);
    assert_eq!(b.members[h].character.positive.armor_turns, 2);
    let r = b.deal_damage(f, h, 1000, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    assert_eq!(r.actual, 500);
    assert_eq!(b.members[h].character.positive.armor_accumulated, 1000);
}
#[test]
fn charged_armor_keeps_twenty_percent() {
    let mut b = arena(2, "holder\n\nfoe");
    let h = index(&b, "holder");
    let f = index(&b, "foe");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    b.members[h].character.positive.charge = true;
    cast(&mut b, h);
    assert!(b.members[h].character.positive.armor_charged);
    let r = b.deal_damage(f, h, 1000, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    assert_eq!(r.actual, 200);
    assert_eq!(b.members[h].character.positive.armor_accumulated, 1000);
}
#[test]
fn armor_recasts_are_blocked_while_active() {
    let mut b = arena(3, "holder\n\nfoe");
    let h = index(&b, "holder");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    cast(&mut b, h);
    assert!(b.skill_targets(h, skills::ARMOR).is_empty());
    assert!(b.cast_skill(h, h, skills::ARMOR, &mut Vec::new()).is_err());
}
#[test]
fn armor_releases_after_two_actions_to_one_target() {
    let mut b = arena(4, "holder\n\nfoe");
    let h = index(&b, "holder");
    let f = index(&b, "foe");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    cast(&mut b, h);
    b.deal_damage(f, h, 1000, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    let foe_hp = b.members[f].character.hp;
    let before = b.members[h].character.clone();
    b.tick_statuses(h, &before, &mut Vec::new()).unwrap();
    assert_eq!(b.members[h].character.positive.armor_turns, 1);
    let before = b.members[h].character.clone();
    let mut events = Vec::new();
    b.tick_statuses(h, &before, &mut events).unwrap();
    assert_eq!(b.members[h].character.positive.armor_turns, 0);
    assert!(events.iter().any(|e| e.text.ends_with("使用能量释放，从防护中解除")));
    assert_eq!(b.members[f].character.hp, foe_hp - 1000);
}
#[test]
fn charged_release_uses_four_times_the_accumulated_damage() {
    let mut b = arena(5, "holder\n\nfoe");
    let h = index(&b, "holder");
    let f = index(&b, "foe");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    b.members[h].character.positive.charge = true;
    cast(&mut b, h);
    b.deal_damage(f, h, 1000, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    let foe_hp = b.members[f].character.hp;
    for _ in 0..2 {
        let before = b.members[h].character.clone();
        b.tick_statuses(h, &before, &mut Vec::new()).unwrap();
    }
    assert_eq!(b.members[f].character.hp, foe_hp - 4000);
}
#[test]
fn release_splits_the_total_across_up_to_five_enemies() {
    let mut b = arena(6, "holder\n\nfoe1\nfoe2\nfoe3");
    let h = index(&b, "holder");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    cast(&mut b, h);
    for id in 0..b.members.len() {
        if id != h {
            b.deal_damage(id, h, 400, DamageType::Physical, DamageCause::BasicAttack).unwrap();
        }
    }
    assert_eq!(b.members[h].character.positive.armor_accumulated, 1200);
    let before: Vec<i32> = b.members.iter().map(|m| m.character.hp).collect();
    for _ in 0..2 {
        let snapshot = b.members[h].character.clone();
        b.tick_statuses(h, &snapshot, &mut Vec::new()).unwrap();
    }
    let lost: i32 = b
        .members
        .iter()
        .zip(&before)
        .filter(|(m, _)| m.character.name != "holder")
        .map(|(m, hp)| hp - m.character.hp)
        .sum();
    assert_eq!(lost, 1200);
}
#[test]
fn purify_settles_the_shield_immediately() {
    let mut b = arena(7, "holder\n\npurifier");
    let h = index(&b, "holder");
    let p = index(&b, "purifier");
    b.members[h].character.skills.set_level(skills::ARMOR, 104);
    b.members[p].character.skills.set_level(17, 255);
    cast(&mut b, h);
    b.deal_damage(p, h, 1000, DamageType::Physical, DamageCause::BasicAttack).unwrap();
    let foe_hp = b.members[p].character.hp;
    let mut settled = false;
    for _ in 0..64 {
        b.members[h].character.hp = 100000;
        let mut events = Vec::new();
        b.purify_with_events(p, h, &mut events).unwrap();
        if b.members[h].character.positive.armor_turns == 0 {
            assert!(events.iter().any(|e| e.text.ends_with("使用能量释放，从防护中解除")));
            settled = true;
            break;
        }
    }
    assert!(settled);
    assert_eq!(b.members[h].character.positive.armor_accumulated, 0);
    assert!(b.members[p].character.hp < foe_hp);
}
#[test]
fn armor_is_registered_as_an_active_physical_skill() {
    assert_eq!(skills::NAMES[skills::ARMOR], "偏转护盾");
    assert!(skills::is_active(skills::ARMOR));
    assert_eq!(skills::damage_type(skills::ARMOR), Some(DamageType::Physical));
    assert!(skills::accepts_damage_type(skills::ARMOR, DamageType::Physical));
}
