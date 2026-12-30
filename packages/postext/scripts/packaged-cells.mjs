// Match StubCtx at the 10.5pt, 300dpi measure of the article frames.
// The suites compose books at module load, before any beforeAll hook.
import { readFileSync } from 'node:fs';
import { afterAll } from 'vitest';
import { forgetMeasuredFaces, noteMeasuredFace } from '../dist/shaping/index.js';

const file = new URL('../src/__tests__/fixtures/measurement/Unit160.ttf', import.meta.url);
noteMeasuredFace('EB Garamond', 400, 'normal', readFileSync(file));
afterAll(() => forgetMeasuredFaces(['EB Garamond']));
