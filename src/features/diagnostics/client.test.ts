import { expect, it } from 'vitest';
import { inspectEnvironment } from './client';

it('does not invent environment results outside the desktop app', async () => {
  await expect(inspectEnvironment()).rejects.toThrow('Abre Kubo como aplicación de escritorio');
});
