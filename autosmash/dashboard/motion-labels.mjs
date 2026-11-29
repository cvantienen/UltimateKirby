// Hash40 is length-in-bytes followed by CRC32, verified in the pinned skyline-smash SDK.
// Beginner explanation: this calculates the identity of a known name; it cannot reverse arbitrary hashes.
export function calculateMotionHash40(motionName) {
  const encodedMotionName = Buffer.from(motionName, 'utf8');
  let runningChecksum = 0xFFFFFFFF;
  for (const characterByte of encodedMotionName) {
    runningChecksum ^= characterByte;
    for (let checksumBit = 0; checksumBit < 8; checksumBit++) {
      runningChecksum = (runningChecksum >>> 1) ^ ((runningChecksum & 1) ? 0xEDB88320 : 0);
    }
  }
  return ((BigInt(encodedMotionName.length) << 32n) | BigInt((runningChecksum ^ 0xFFFFFFFF) >>> 0)).toString();
}

// A deliberately small vocabulary of conventional motion-kind names, not ACMD game_* script hashes.
// Each name is confirmed only when its computed hash exactly matches an incoming motion identifier.
const COMMON_MOTION_NAMES = Object.freeze({
  wait: 'Idle', wait_2: 'Idle variation 2', wait_3: 'Idle variation 3',
  walk_slow: 'Slow walk', walk_middle: 'Walk', walk_fast: 'Fast walk',
  dash: 'Dash start', run: 'Run', run_brake: 'Running brake', turn: 'Turn', turn_dash: 'Turning dash',
  jump_squat: 'Jump preparation', jump_f: 'Forward jump', jump_b: 'Backward jump',
  jump_aerial_f: 'Forward midair jump', jump_aerial_b: 'Backward midair jump',
  fall: 'Fall', fall_aerial: 'Aerial fall', fall_special: 'Helpless fall',
  landing_heavy: 'Heavy landing', landing_light: 'Light landing', squat: 'Crouch', squat_wait: 'Crouch hold', squat_rv: 'Stand from crouch',
  attack_11: 'Jab 1', attack_12: 'Jab 2', attack_13: 'Jab 3', attack_100: 'Rapid jab', attack_100_end: 'Rapid jab finisher',
  attack_dash: 'Dash attack', attack_s3_s: 'Forward tilt', attack_s3_hi: 'Upward-angled forward tilt', attack_s3_lw: 'Downward-angled forward tilt',
  attack_hi3: 'Up tilt', attack_lw3: 'Down tilt', attack_s4_s: 'Forward smash', attack_hi4: 'Up smash', attack_lw4: 'Down smash',
  attack_air_n: 'Neutral aerial', attack_air_f: 'Forward aerial', attack_air_b: 'Back aerial', attack_air_hi: 'Up aerial', attack_air_lw: 'Down aerial',
  guard_on: 'Raise shield', guard: 'Shield', guard_off: 'Lower shield', escape: 'Spot dodge', escape_f: 'Forward roll', escape_b: 'Backward roll', escape_air: 'Air dodge',
  catch: 'Standing grab', catch_dash: 'Dash grab', catch_turn: 'Pivot grab', catch_wait: 'Grab hold', catch_attack: 'Pummel',
  throw_f: 'Forward throw', throw_b: 'Back throw', throw_hi: 'Up throw', throw_lw: 'Down throw',
  cliff_catch: 'Ledge grab', cliff_wait: 'Ledge hang', cliff_climb_quick: 'Quick ledge get-up', cliff_attack_quick: 'Quick ledge attack', cliff_escape_quick: 'Quick ledge roll'
});
const MOTION_LABELS_BY_HASH = new Map();
for (const [motionName, motionDescription] of Object.entries(COMMON_MOTION_NAMES)) {
  const hashedMotionIdentifier = calculateMotionHash40(motionName);
  const matchingNames = MOTION_LABELS_BY_HASH.get(hashedMotionIdentifier) ?? [];
  matchingNames.push({ motionName, motionDescription });
  MOTION_LABELS_BY_HASH.set(hashedMotionIdentifier, matchingNames);
}

// Unknown hashes and collisions remain explicit; no status-based animation guess is made.
export function describeMotionIdentifier(motionIdentifier) {
  if (motionIdentifier === undefined || motionIdentifier === null) {
    return { motionLabel: 'Animation identity unavailable in legacy packet', motionName: null, motionMappingVerified: false };
  }
  const exactMotionIdentifier = BigInt(motionIdentifier).toString();
  const candidates = MOTION_LABELS_BY_HASH.get(exactMotionIdentifier);
  if (candidates?.length === 1) {
    return { motionLabel: candidates[0].motionDescription, motionName: candidates[0].motionName, motionMappingVerified: true };
  }
  return { motionLabel: candidates?.length ? `Ambiguous animation identity: ${candidates.map(candidate => candidate.motionName).join(' / ')}`
      : `Animation identity not mapped (Hash40 0x${BigInt(motionIdentifier).toString(16)})`,
    motionName: null, motionMappingVerified: false };
}
