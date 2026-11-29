import test from 'node:test';
import assert from 'node:assert/strict';
import { calculateMotionHash40, describeMotionIdentifier } from '../dashboard/motion-labels.mjs';
import { labelFighterObservation } from '../dashboard/reference-labels.mjs';
import { STREAM_FIELD_DEFINITIONS } from '../dashboard/field-definitions.mjs';

// CRC32's independent standard check value verifies the checksum, not just a self-roundtrip.
test('known Hash40 names label exact animations without guessing unknown hashes', () => {
  assert.equal(calculateMotionHash40('123456789'), ((9n << 32n) | 0xCBF43926n).toString());
  const jabMotion = describeMotionIdentifier(calculateMotionHash40('attack_11'));
  assert.equal(jabMotion.motionName, 'attack_11');
  assert.equal(jabMotion.motionLabel, 'Jab 1');
  assert.equal(jabMotion.motionMappingVerified, true);
  assert.equal(describeMotionIdentifier('1').motionMappingVerified, false);
  assert.match(describeMotionIdentifier('1').motionLabel, /not mapped/);
  assert.equal(describeMotionIdentifier(undefined).motionName, null);
});

test('native character IDs are not roster order and unknown values remain visible', () => {
  const kirbySample = labelFighterObservation({ fighterKind: 6, statusKind: 0, situationKind: 2, facingDirection: -1 });
  assert.equal(kirbySample.fighterName, 'Kirby');
  assert.equal(kirbySample.statusLabel, 'Standing / idle');
  assert.equal(kirbySample.situationLabel, 'Airborne');
  assert.deepEqual(kirbySample.statusNativeNames, ['WAIT']);
  const unknownSample = labelFighterObservation({ fighterKind: 9999, statusKind: 9999, situationKind: 9999, facingDirection: 0 });
  assert.equal(unknownSample.fighterMappingVerified, false);
  assert.match(unknownSample.fighterName, /9999/);
  assert.match(unknownSample.statusLabel, /9999/);
  assert.match(unknownSample.facingLabel, /Nonstandard/);
  assert.equal(unknownSample.fighterImageUrl, null);
});

test('shared fighter-specific status numbers use character-scoped meanings', () => {
  const marioStatus = labelFighterObservation({ fighterKind: 0, statusKind: 481, situationKind: 0, facingDirection: 1 });
  const captainStatus = labelFighterObservation({ fighterKind: 11, statusKind: 481, situationKind: 0, facingDirection: 1 });
  assert.deepEqual(marioStatus.statusNativeNames, ['SPECIAL_LW_CHARGE']);
  assert.deepEqual(captainStatus.statusNativeNames, ['SPECIAL_N_TURN']);
  assert.equal(marioStatus.statusLabel, 'down special charge');
  assert.equal(captainStatus.statusLabel, 'neutral special turn');
  assert.notEqual(marioStatus.statusLabel, captainStatus.statusLabel);
  assert.match(captainStatus.statusMappingNote, /Character-scoped/);
});

test('all raw fighter observation fields have human-readable definitions and units', () => {
  for (const fieldName of ['playerEntryIdentifier', 'fighterObjectIdentifier', 'fighterKind', 'statusKind', 'situationKind',
    'positionX', 'positionY', 'facingDirection', 'damagePercent', 'animationFrame', 'motionIdentifier', 'remainingStocks',
    'velocityX', 'velocityY', 'sampleSequence', 'ageMs']) {
    const definition = STREAM_FIELD_DEFINITIONS[fieldName];
    assert.ok(definition?.label && definition.unit && definition.description, fieldName);
  }
});
