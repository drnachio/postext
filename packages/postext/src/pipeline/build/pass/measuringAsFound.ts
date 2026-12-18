// What a pass sets for its own measuring, put back when it ends.
import { setSymbolFont, symbolFont } from '../../../measure/font.js';
import { getCjkLineBreak, setCjkLineBreak } from '../../../measure/cjk/cjkClasses.js';
import { getSlashBreaks, setSlashBreaks } from '../../../measure/breakRules.js';
import { getCjkComposition, setCjkComposition } from '../../../measure/cjk/cjkPunctuation.js';
import { getMeasureWritingMode, getMeasureRegion, getMeasureUprightDigits, setMeasureWritingMode, setMeasureUprightDigits } from '../../../measure/vertical.js';
import { getMeasureDirection, getMeasureArabicNumbers, setMeasureArabicNumbers, setMeasureDirection } from '../../../measure/rtl/bidiLines.js';
import { getMeasureScriptContext, setMeasureScriptContext } from '../../../measure/script.js';
import { getMeasureLanguage, setMeasureLanguage } from '../../../measure/canvas.js';
import { setColumnObstacleSource } from '../../floats/textWrap.js';

export interface MeasuringStateSnapshot {
  lineBreak: ReturnType<typeof getCjkLineBreak>;
  composition: ReturnType<typeof getCjkComposition>;
  writingMode: ReturnType<typeof getMeasureWritingMode>;
  region: ReturnType<typeof getMeasureRegion>;
  uprightDigits: ReturnType<typeof getMeasureUprightDigits>;
  direction: ReturnType<typeof getMeasureDirection>;
  arabicNumbers: ReturnType<typeof getMeasureArabicNumbers>;
  scriptContext: ReturnType<typeof getMeasureScriptContext>;
  language: ReturnType<typeof getMeasureLanguage>;
  slashBreaks: ReturnType<typeof getSlashBreaks>;
  symbols: ReturnType<typeof symbolFont>;
}

export function captureMeasuringState(): MeasuringStateSnapshot {
  return {
    lineBreak: getCjkLineBreak(),
    composition: getCjkComposition(),
    writingMode: getMeasureWritingMode(),
    region: getMeasureRegion(),
    uprightDigits: getMeasureUprightDigits(),
    direction: getMeasureDirection(),
    arabicNumbers: getMeasureArabicNumbers(),
    scriptContext: getMeasureScriptContext(),
    language: getMeasureLanguage(),
    slashBreaks: getSlashBreaks(),
    symbols: symbolFont(),
  };
}

function applyMeasuringState(s: MeasuringStateSnapshot): void {
  setSymbolFont(s.symbols);
  setSlashBreaks(s.slashBreaks);
  setMeasureLanguage(s.language);
  setMeasureScriptContext(s.scriptContext);
  setMeasureArabicNumbers(s.arabicNumbers);
  setCjkLineBreak(s.lineBreak);
  setCjkComposition(s.composition);
  setMeasureWritingMode(s.writingMode, s.region);
  setMeasureUprightDigits(s.uprightDigits);
  setMeasureDirection(s.direction);
}

/**
 * Run `pass`, which sets the CJK line-break level, the CJK composition and
 * the writing mode text is measured in for its own measuring, and the
 * symbol font every font string lists (#1460); what the caller had in
 * force is put back when it ends, also when it throws (a cancelled build),
 * so text measured outside a build reads as it did before it.
 */
export function withMeasuringAsFound<T>(pass: () => T): T {
  const prev = captureMeasuringState();
  const obstacles = setColumnObstacleSource(undefined);
  try {
    return pass();
  } finally {
    setColumnObstacleSource(obstacles);
    applyMeasuringState(prev);
  }
}

/** Run `fn` with a previously captured pass measuring state active, restoring
 *  whatever the caller had in force on return (used for deferred passFinish). */
export function withMeasuringState<T>(state: MeasuringStateSnapshot, fn: () => T): T {
  return withMeasuringAsFound(() => {
    applyMeasuringState(state);
    return fn();
  });
}
