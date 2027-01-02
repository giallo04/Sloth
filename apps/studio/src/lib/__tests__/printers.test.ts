import { describe, expect, it } from 'vitest';
import { declaredPrinter } from '../viewport/printers';

describe('declaredPrinter', () => {
  it('reads a known printer from the model', () => {
    expect(declaredPrinter('meta {\n  printer: "bambu-h2d",\n}')).toBe('bambu-h2d');
  });
  it('ignores unknown names and comments', () => {
    expect(declaredPrinter('printer: "nope"')).toBeNull();
    expect(declaredPrinter('// printer: "bambu-a1"')).toBeNull();
  });
});
