import { expect, it } from 'vitest';
import { slot } from './identity';

// Expected values were produced by the Rust function in kokogram-ui/src/identity.rs.
it('matches the desktop client slot for the same name', () => {
  const want: [string, number, number][] = [['alice', 7, 6], ['bob', 4, 4], ['koko hq', 0, 6], ['family', 1, 9], ['x.y-z_1', 1, 0], ['Ünï', 0, 4]];
  for (const [n, g, c] of want) expect(slot(n)).toEqual({ glyph: g, color: c });
  expect(slot('ALICE')).toEqual(slot('alice'));
});
