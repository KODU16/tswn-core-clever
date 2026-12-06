//! 25～34号被动接入后的独立结算测试。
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
#[test]
fn idle_passives_are_implemented_but_never_selected() {
    for id in 25..=34 {
        assert!(skills::implemented(id), "技能{id}");
        assert!(!skills::is_active(id), "技能{id}");
    }
    assert!(skills::is_active(skills::ARMOR));
    assert!(skills::implemented(skills::ARMOR));
}
#[test]
fn defend_halves_hostile_damage() {
    let mut b = arena(1, "attacker\n\ndefender");
    let d = index(&b, "defender");
    b.members[d].character.skills.set_level(skills::DEFEND, 255);
    let mut halves = 0;
    for _ in 0..64 {
        b.members[d].character.hp = 100000;
        let r = b.deal_damage(0, d, 1000, DamageType::Physical, DamageCause::BasicAttack).unwrap();
        assert!(matches!(r.actual, 500 | 1000));
        halves += i32::from(r.actual == 500);
    }
    assert!(halves > 32);
}
#[test]
fn guard_redirects_half_power_to_the_protector() {
    let mut b = arena(2, "guard\nally\n\nfoe");
    let guard = index(&b, "guard");
    let ally = index(&b, "ally");
    let foe = index(&b, "foe");
    b.members[guard].character.skills.set_level(skills::PROTECT, 255);
    b.refresh_protect(guard);
    assert_eq!(b.members[guard].character.positive.protect_target, Some(ally));
    let hp = b.members[ally].character.hp;
    let guard_hp = b.members[guard].character.hp;
    let mut events = Vec::new();
    let hit = b
        .strike_power(foe, ally, None, DamageType::Physical, 5000.0, 0, true, &mut events)
        .unwrap();
    assert_eq!(hit, 0);
    assert_eq!(b.members[ally].character.hp, hp);
    assert!(b.members[guard].character.hp < guard_hp);
    assert!(events.iter().any(|e| e.text.contains("守护了")));
}
#[test]
fn reflect_returns_damage_to_the_attacker() {
    let mut b = arena(3, "foe\n\ntarget");
    let target = index(&b, "target");
    b.members[target].character.skills.set_level(skills::REFLECT, 255);
    let mut reflected = false;
    for _ in 0..200 {
        b.members[target].character.hp = 100000;
        b.members[0].character.hp = 100000;
        let mut events = Vec::new();
        let hit = b
            .strike_power(0, target, None, DamageType::Physical, 1000.0, 0, true, &mut events)
            .unwrap();
        if hit == 0 && b.members[0].character.hp < 100000 {
            reflected = true;
            break;
        }
    }
    assert!(reflected);
}
#[test]
fn reraise_revives_with_one_to_twelve_hp() {
    let mut b = arena(4, "killer\n\nvictim");
    let victim = index(&b, "victim");
    b.members[victim].character.skills.set_level(skills::RERAISE, 255);
    b.members[victim].character.hp = 1;
    let mut events = Vec::new();
    b.deal_damage_with_events(0, victim, 1000, DamageType::Physical, DamageCause::BasicAttack, &mut events)
        .unwrap();
    let hp = b.members[victim].character.hp;
    assert!((1..=12).contains(&hp));
    assert!(events.iter().any(|e| e.text.contains("护身符")));
}
#[test]
fn merge_takes_the_higher_attrs_and_skill_levels() {
    let mut b = arena(5, "killer\n\nvictim");
    let killer = index(&b, "killer");
    let victim = index(&b, "victim");
    b.members[killer].character.skills.set_level(skills::MERGE, 255);
    b.members[killer].character.attrs[0] = 50;
    b.members[victim].character.attrs[0] = 60;
    b.members[victim].character.skills.set_level(0, 200);
    b.members[victim].character.hp = 1;
    let mut events = Vec::new();
    b.deal_damage_with_events(killer, victim, 1000, DamageType::Physical, DamageCause::BasicAttack, &mut events)
        .unwrap();
    assert_eq!(b.members[killer].character.attrs[0], 60);
    assert_eq!(b.members[killer].character.skills.level(0), Some(200));
    assert!(events.iter().any(|e| e.text.contains("吞噬了")));
}
#[test]
fn zombie_spawns_a_half_stat_minion() {
    let mut b = arena(6, "killer\n\nvictim");
    let killer = index(&b, "killer");
    let victim = index(&b, "victim");
    b.members[killer].character.skills.set_level(skills::ZOMBIE, 255);
    b.members[victim].character.hp = 1;
    b.members[victim].character.attrs[0] = 60;
    b.members[victim].character.attrs[8] = 100;
    let mut events = Vec::new();
    b.deal_damage_with_events(killer, victim, 1000, DamageType::Physical, DamageCause::BasicAttack, &mut events)
        .unwrap();
    assert_eq!(b.members.len(), 3);
    let zombie = &b.members[2];
    assert_eq!(zombie.minion_kind.as_deref(), Some("zombie"));
    assert_eq!(zombie.character.attrs[0], 48);
    assert_eq!(zombie.character.hp, zombie.character.attrs[8] as i32);
    assert!(events.iter().any(|e| e.text.contains("召唤亡灵")));
}
#[test]
fn dying_raises_attrs_once_after_surviving_low_damage() {
    let mut b = arena(7, "attacker\n\ntarget");
    let target = index(&b, "target");
    b.members[target].character.skills.set_level(skills::DYING, 255);
    b.members[target].character.hp = 10;
    let base = b.members[target].character.attrs[0] as i32;
    let mut events = Vec::new();
    b.deal_damage_with_events(0, target, 1, DamageType::Physical, DamageCause::BasicAttack, &mut events)
        .unwrap();
    assert!(b.members[target].character.positive.dying);
    assert_eq!(b.members[target].character.stat(0), base + 50);
    b.deal_damage_with_events(0, target, 1, DamageType::Physical, DamageCause::BasicAttack, &mut events)
        .unwrap();
    assert_eq!(b.members[target].character.stat(0), base + 50);
}
#[test]
fn hide_grants_defense_until_the_next_action() {
    let mut b = arena(8, "target\nally\n\nfoe");
    let target = index(&b, "target");
    b.members[target].character.skills.set_level(skills::HIDE, 255);
    let base = b.members[target].character.attrs[1] as i32;
    let mut events = Vec::new();
    b.deal_damage_with_events(2, target, 1, DamageType::Physical, DamageCause::BasicAttack, &mut events)
        .unwrap();
    assert_eq!(b.members[target].character.positive.hide_bonus, 384);
    assert_eq!(b.members[target].character.stat(1), base + 384);
    assert!(b.begin_action(target).unwrap());
    assert_eq!(b.members[target].character.positive.hide_bonus, 0);
}
#[test]
fn shield_refreshes_at_the_start_of_an_action() {
    let mut b = arena(9, "holder\n\nfoe");
    b.members[0].character.skills.set_level(skills::SHIELD, 255);
    assert!(b.begin_action(0).unwrap());
    assert!((1..=86).contains(&b.members[0].character.positive.shield));
}
