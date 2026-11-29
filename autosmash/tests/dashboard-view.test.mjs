import test from 'node:test';
import assert from 'node:assert/strict';
import { createObservationViewModel, visibleFighters, MAXIMUM_HISTORY_SAMPLES, approvedLocalImagePath, textElement } from '../dashboard/view-model.mjs';

// Small snapshots exercise the browser model without starting a real UDP worker.
function snapshot(sequence, overrides = {}, peerSession = 'switch-a') {
  return { telemetry: { session: 'desktop-a', peerSession, fighterObservations: [{ playerEntryIdentifier: 0, fighterObjectIdentifier: 7, sampleSequence: String(sequence), damagePercent: sequence, ...overrides }] }, operations: {} };
}

test('history is bounded, deduplicated, and resets for session and object identity', () => {
  const model = createObservationViewModel();
  for (let sequence = 0; sequence < 300; sequence++) model.ingest(snapshot(sequence), sequence * 250);
  assert.equal(model.history(0).length, MAXIMUM_HISTORY_SAMPLES);
  assert.equal(model.history(0)[0].damagePercent, 60);
  model.ingest(snapshot(299));
  assert.equal(model.history(0).length, MAXIMUM_HISTORY_SAMPLES);
  model.ingest(snapshot(300, { fighterObjectIdentifier: 8 }));
  assert.equal(model.history(0).length, 1);
  model.ingest(snapshot(1, {}, 'switch-b'));
  assert.equal(model.history(0).length, 1);
  const invalidSnapshot = snapshot(2, { playerEntryIdentifier: 8 }, 'switch-b');
  model.ingest(invalidSnapshot);
  assert.equal(model.history(8).length, 0);
  const copiedHistory = model.history(0);
  copiedHistory.pop();
  assert.equal(model.history(0).length, 1);
});

test('pause freezes only display, disconnect clears old snapshot, resume gets collected history', () => {
  const model = createObservationViewModel();
  model.ingest(snapshot(1));
  model.setPaused(true);
  model.ingest(snapshot(2));
  assert.equal(model.snapshot.telemetry.fighterObservations[0].damagePercent, 1);
  assert.equal(model.history(0).length, 1);
  model.setPaused(false);
  assert.equal(model.snapshot.telemetry.fighterObservations[0].damagePercent, 2);
  assert.equal(model.history(0).length, 2);
  model.setPaused(true);
  model.ingest(snapshot(3, {}, 'switch-b'));
  assert.equal(model.history(0).length, 1, 'new sessions cannot keep a frozen previous session');
  model.disconnect();
  assert.equal(model.snapshot, null);
  assert.deepEqual(model.history(0), []);
  model.setPaused(false);
  assert.equal(model.snapshot, null, 'resume never resurrects disconnected data');
});

test('filters retain unknown native values and sorting does not mutate incoming observations', () => {
  const observations = [
    { playerEntryIdentifier: 1, fighterName: 'Kirby', fighterKind: 6, situationKind: 2, statusLabel: 'fall', damagePercent: 12 },
    { playerEntryIdentifier: 0, fighterName: 'Unknown fighter kind 999', fighterKind: 999, situationKind: 77, damagePercent: 60 },
  ];
  assert.equal(visibleFighters(observations, { query: '999', situation: '77' }).length, 1);
  assert.equal(visibleFighters(observations, { query: 'fall' })[0].fighterName, 'Kirby');
  assert.equal(visibleFighters(observations, { sort: 'damage' })[0].playerEntryIdentifier, 0);
  assert.equal(observations[0].playerEntryIdentifier, 1);
  assert.deepEqual(visibleFighters(observations, { query: 'not present' }), []);
});

test('dangerous labels remain literal text and only root-relative approved image shapes are accepted', () => {
  const dangerousText = '<img src=x onerror=alert(1)><script>alert(2)</script>';
  const documentMock = { createElement: tagName => ({ tagName, set innerHTML(_) { throw new Error('HTML injection'); } }) };
  assert.equal(textElement(documentMock, 'span', dangerousText).textContent, dangerousText);
  assert.equal(approvedLocalImagePath('/approved/character.png'), '/approved/character.png');
  assert.equal(approvedLocalImagePath('/local-assets/kirby/forward_air.gif'), '/local-assets/kirby/forward_air.gif');
  assert.equal(approvedLocalImagePath('/local-assets/kirby/portrait.webp'), '/local-assets/kirby/portrait.webp');
  for (const imagePath of ['/local-assets/kirby%2fforward_air.gif', '/local-assets/%2e%2e/portrait.webp', '/local-assets/kirby/portrait.svg', '/local-assets/kirby%5cportrait.png', '/local-assets/%252e%252e/portrait.png']) assert.equal(approvedLocalImagePath(imagePath), null);
  for (const imagePath of ['https://example.com/a.png', '//example.com/a.png', '/a.png?remote=1', '/a.png#x', '/a/../b.png', '/a\\b.png', 'data:image/png;base64,x', '/a%2fb.png']) assert.equal(approvedLocalImagePath(imagePath), null);
});
