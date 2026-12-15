// Zero-dependency YAML 1.1/1.2 parser for Postext front matter, CSL-YAML
// (`:::references`) and glossary definitions (`:::terms`) (#2183).

import { parseDoubleQuoted, parsePlainScalar, parseSingleQuoted, YamlSyntaxError } from './scalars.js';
import { isLineBreak, isWsOrBreak, parseFlowMapping, parseFlowSequence, setKey, type YamlCursor } from './flow.js';

export { YamlSyntaxError } from './scalars.js';

class YamlParser implements YamlCursor {
  pos = 0;
  line: number;
  col = 0;

  constructor(readonly src: string, lineOffset = 0) {
    this.line = lineOffset;
  }

  eof(): boolean {
    return this.pos >= this.src.length;
  }

  peek(offset = 0): string {
    return this.src[this.pos + offset] ?? '';
  }

  advance(): string {
    const ch = this.src[this.pos++] ?? '';
    if (ch === '\r') {
      if (this.src[this.pos] === '\n') this.pos++;
      this.line++;
      this.col = 0;
      return '\n';
    }
    if (ch === '\n') {
      this.line++;
      this.col = 0;
      return '\n';
    }
    this.col++;
    return ch;
  }

  private skipSpaces(): void {
    while (this.pos < this.src.length) {
      const ch = this.src[this.pos]!;
      if (ch === ' ' || ch === '\t') { this.pos++; this.col++; }
      else break;
    }
  }

  skipComment(): void {
    if (this.peek() !== '#') return;
    while (this.pos < this.src.length && !isLineBreak(this.src[this.pos]!)) {
      this.pos++;
      this.col++;
    }
  }

  private consumeBreak(): boolean {
    const ch = this.peek();
    if (ch !== '\r' && ch !== '\n') return false;
    this.advance();
    return true;
  }

  private assertEndOfLine(reason = 'can not read a block mapping entry; unexpected trailing content'): void {
    this.skipSpaces();
    this.skipComment();
    if (!this.eof() && !isLineBreak(this.peek())) {
      throw new YamlSyntaxError(reason, this.line, this.col);
    }
    this.consumeBreak();
  }

  /** Skip blank lines and comment-only lines, leaving cursor at the first
   *  non-space character of the next content line (so `this.col` is its indent). */
  private skipEmptyLines(): number {
    let blankLines = 0;
    while (!this.eof()) {
      const startPos = this.pos;
      const startLine = this.line;
      let sawTab = false;
      while (!this.eof()) {
        const ch = this.peek();
        if (ch === ' ') { this.pos++; this.col++; }
        else if (ch === '\t') { sawTab = true; this.pos++; this.col++; }
        else break;
      }
      if (this.eof()) return blankLines;
      const ch = this.peek();
      if (isLineBreak(ch)) {
        this.consumeBreak();
        blankLines++;
        continue;
      }
      if (ch === '#') {
        this.skipComment();
        this.consumeBreak();
        continue;
      }
      if (sawTab && startPos !== this.pos) {
        throw new YamlSyntaxError('bad indentation of a mapping entry', startLine, this.col);
      }
      return blankLines;
    }
    return blankLines;
  }

  private isDocEnd(): boolean {
    if (this.col !== 0) return false;
    const s = this.src;
    if (s.startsWith('...', this.pos) && isWsOrBreak(s[this.pos + 3] ?? '')) return true;
    return false;
  }

  private isSeqIndicator(): boolean {
    return this.peek() === '-' && isWsOrBreak(this.peek(1));
  }

  private isBlockScalarStart(): boolean {
    const ch = this.peek();
    if (ch !== '|' && ch !== '>') return false;
    let i = this.pos + 1;
    let sawChomp = false;
    let sawIndent = false;
    while (i < this.src.length) {
      const c = this.src[i]!;
      if (!sawChomp && (c === '-' || c === '+')) { sawChomp = true; i++; }
      else if (!sawIndent && c >= '1' && c <= '9') { sawIndent = true; i++; }
      else break;
    }
    while (i < this.src.length && (this.src[i] === ' ' || this.src[i] === '\t')) i++;
    const tail = this.src[i] ?? '';
    return tail === '' || tail === '\n' || tail === '\r' || tail === '#';
  }

  /** Whether the current line (starting at `this.pos`) begins a mapping entry
   *  (`key:` followed by whitespace, break, or EOF). */
  private isMappingLine(): boolean {
    const ch = this.peek();
    if (ch === '"' || ch === '\'') {
      try {
        const q = ch === '"'
          ? parseDoubleQuoted(this.src, this.pos, this.line, this.col)
          : parseSingleQuoted(this.src, this.pos, this.line, this.col);
        let i = q.end;
        while (i < this.src.length && (this.src[i] === ' ' || this.src[i] === '\t')) i++;
        return this.src[i] === ':' && isWsOrBreak(this.src[i + 1] ?? '');
      } catch {
        return false;
      }
    }
    if (ch === '[' || ch === '{' || ch === '-' && isWsOrBreak(this.peek(1))) return false;
    return this.findBlockColon(this.pos) >= 0;
  }

  /** Find the first `:` on the current line that is followed by whitespace/EOL,
   *  stopping before any `#` comment. Returns `-1` if none exists. */
  private findBlockColon(from: number): number {
    for (let i = from; i < this.src.length; i++) {
      const ch = this.src[i]!;
      if (isLineBreak(ch)) return -1;
      if (ch === '#' && i > from && (this.src[i - 1] === ' ' || this.src[i - 1] === '\t')) return -1;
      if (ch === ':' && isWsOrBreak(this.src[i + 1] ?? '')) return i;
    }
    return -1;
  }

  parseDocument(): unknown {
    this.skipEmptyLines();
    if (this.eof()) return undefined;
    if (this.col === 0 && this.src.startsWith('---', this.pos) && isWsOrBreak(this.src[this.pos + 3] ?? '')) {
      this.pos += 3;
      this.col += 3;
      this.assertEndOfLine();
      this.skipEmptyLines();
      if (this.eof() || this.isDocEnd()) return undefined;
    }
    const rootIndent = this.col;
    const value = this.parseBlockNode(rootIndent, -1);
    this.skipEmptyLines();
    if (this.isDocEnd()) {
      this.pos += 3;
      this.col += 3;
      this.assertEndOfLine();
      this.skipEmptyLines();
    }
    if (!this.eof()) {
      throw new YamlSyntaxError('can not read a block mapping entry; unexpected trailing content', this.line, this.col);
    }
    return value;
  }

  private parseBlockNode(indent: number, parentIndent: number): unknown {
    const ch = this.peek();
    if (ch === '[') {
      const arr = parseFlowSequence(this);
      this.assertEndOfLine();
      return arr;
    }
    if (ch === '{') {
      const obj = parseFlowMapping(this);
      this.assertEndOfLine();
      return obj;
    }
    if (this.isBlockScalarStart()) return this.parseBlockScalar(parentIndent);
    if (this.isSeqIndicator()) return this.parseBlockSequence(indent);
    if (this.isMappingLine()) return this.parseBlockMapping(indent);
    if (ch === '"' || ch === '\'') {
      const q = this.readQuoted();
      this.assertEndOfLine();
      return q;
    }
    return this.parseBlockPlainScalar(parentIndent);
  }

  readQuoted(): string {
    const ch = this.peek();
    const res = ch === '"'
      ? parseDoubleQuoted(this.src, this.pos, this.line, this.col)
      : parseSingleQuoted(this.src, this.pos, this.line, this.col);
    this.pos = res.end;
    this.line = res.line;
    this.col = res.column;
    return res.value;
  }

  private parseBlockMapping(mapIndent: number): Record<string, unknown> {
    const out: Record<string, unknown> = {};
    while (!this.eof()) {
      this.skipEmptyLines();
      if (this.eof() || this.isDocEnd()) break;
      if (this.col < mapIndent) break;
      if (this.col > mapIndent) {
        throw new YamlSyntaxError('bad indentation of a mapping entry', this.line, this.col);
      }
      if (this.isSeqIndicator()) break;

      const key = this.readBlockMappingKey();
      this.skipSpaces();

      const ch = this.peek();
      if (this.eof() || isLineBreak(ch) || ch === '#') {
        this.skipComment();
        this.consumeBreak();
        this.skipEmptyLines();
        if (this.eof() || this.isDocEnd() || this.col < mapIndent) {
          setKey(out, key, null);
        } else if (this.col === mapIndent) {
          setKey(out, key, this.isSeqIndicator() ? this.parseBlockSequence(this.col) : null);
        } else {
          setKey(out, key, this.parseBlockNode(this.col, mapIndent));
        }
        continue;
      }

      if (ch === '[') {
        const val = parseFlowSequence(this);
        this.assertEndOfLine();
        setKey(out, key, val);
      } else if (ch === '{') {
        const val = parseFlowMapping(this);
        this.assertEndOfLine();
        setKey(out, key, val);
      } else if (this.isBlockScalarStart()) {
        setKey(out, key, this.parseBlockScalar(mapIndent));
      } else if (ch === '"' || ch === '\'') {
        const val = this.readQuoted();
        this.assertEndOfLine('can not read a block mapping entry; unexpected trailing content');
        setKey(out, key, val);
      } else {
        setKey(out, key, this.parseBlockPlainScalar(mapIndent));
      }
    }
    return out;
  }

  private readBlockMappingKey(): string {
    const ch = this.peek();
    if (ch === '"' || ch === '\'') {
      const key = this.readQuoted();
      this.skipSpaces();
      if (this.peek() !== ':' || !isWsOrBreak(this.peek(1))) {
        throw new YamlSyntaxError('can not read a block mapping entry; a key must be followed by ":"', this.line, this.col);
      }
      this.advance();
      return key;
    }
    const colon = this.findBlockColon(this.pos);
    if (colon < 0) {
      throw new YamlSyntaxError('can not read a block mapping entry; a multiline key may not be an implicit key', this.line, this.col);
    }
    const rawKey = this.src.slice(this.pos, colon).trim();
    this.col += colon - this.pos + 1;
    this.pos = colon + 1;
    return rawKey;
  }

  private parseBlockSequence(seqIndent: number): unknown[] {
    const out: unknown[] = [];
    while (!this.eof()) {
      this.skipEmptyLines();
      if (this.eof() || this.isDocEnd()) break;
      if (this.col < seqIndent) break;
      if (this.col > seqIndent) {
        throw new YamlSyntaxError('bad indentation of a sequence entry', this.line, this.col);
      }
      if (!this.isSeqIndicator()) break;

      this.advance(); // consume '-'
      this.skipSpaces();
      const ch = this.peek();
      if (this.eof() || isLineBreak(ch) || ch === '#') {
        this.skipComment();
        this.consumeBreak();
        this.skipEmptyLines();
        if (this.eof() || this.isDocEnd() || this.col <= seqIndent) {
          out.push(null);
        } else {
          out.push(this.parseBlockNode(this.col, seqIndent));
        }
        continue;
      }

      const itemCol = this.col;
      if (ch === '[') {
        const val = parseFlowSequence(this);
        this.assertEndOfLine();
        out.push(val);
      } else if (ch === '{') {
        const val = parseFlowMapping(this);
        this.assertEndOfLine();
        out.push(val);
      } else if (this.isBlockScalarStart()) {
        out.push(this.parseBlockScalar(seqIndent));
      } else if (this.isSeqIndicator()) {
        out.push(this.parseBlockSequence(itemCol));
      } else if (this.isMappingLine()) {
        out.push(this.parseBlockMapping(itemCol));
      } else if (ch === '"' || ch === '\'') {
        const val = this.readQuoted();
        this.assertEndOfLine('can not read a block sequence entry; unexpected trailing content');
        out.push(val);
      } else {
        out.push(this.parseBlockPlainScalar(seqIndent));
      }
    }
    return out;
  }

  private readPlainLineSlice(): string {
    const start = this.pos;
    const startCol = this.col;
    let end = start;
    while (this.pos < this.src.length) {
      const ch = this.src[this.pos]!;
      if (isLineBreak(ch)) break;
      if (ch === '#' && this.pos > start && (this.src[this.pos - 1] === ' ' || this.src[this.pos - 1] === '\t')) {
        this.skipComment();
        break;
      }
      if (ch === ':' && isWsOrBreak(this.src[this.pos + 1] ?? '')) {
        throw new YamlSyntaxError('incomplete explicit mapping pair; a key node is missed', this.line, startCol + (this.pos - start));
      }
      this.pos++;
      this.col++;
      end = this.pos;
    }
    return this.src.slice(start, end).trimEnd();
  }

  private parseBlockPlainScalar(parentIndent: number): unknown {
    let text = this.readPlainLineSlice();
    this.consumeBreak();

    while (!this.eof()) {
      const savePos = this.pos;
      const saveLine = this.line;
      const saveCol = this.col;
      const blanks = this.skipEmptyLines();
      if (this.eof() || this.isDocEnd() || this.col <= parentIndent) {
        this.pos = savePos;
        this.line = saveLine;
        this.col = saveCol;
        break;
      }
      if (this.isMappingLine() || this.isSeqIndicator()) {
        throw new YamlSyntaxError('bad indentation of a mapping entry', this.line, this.col);
      }
      const next = this.readPlainLineSlice();
      this.consumeBreak();
      text += (blanks > 0 ? '\n'.repeat(blanks) : ' ') + next;
    }
    return parsePlainScalar(text);
  }

  private parseBlockScalar(parentIndent: number): string {
    const style = this.advance(); // '|' or '>'
    let chomp: 'clip' | 'strip' | 'keep' = 'clip';
    let explicitIndent = 0;
    while (!this.eof()) {
      const c = this.peek();
      if (c === '-' && chomp === 'clip') { chomp = 'strip'; this.advance(); }
      else if (c === '+' && chomp === 'clip') { chomp = 'keep'; this.advance(); }
      else if (c >= '1' && c <= '9' && explicitIndent === 0) { explicitIndent = Number(c); this.advance(); }
      else break;
    }
    this.assertEndOfLine('invalid block scalar header');

    const lines: string[] = [];
    let contentIndent = explicitIndent > 0 ? Math.max(0, parentIndent) + explicitIndent : -1;

    while (!this.eof()) {
      const lineStart = this.pos;
      const lineNum = this.line;
      let spaces = 0;
      while (this.pos < this.src.length && this.src[this.pos] === ' ') {
        spaces++;
        this.pos++;
        this.col++;
      }
      if (this.eof() || isLineBreak(this.peek())) {
        lines.push(contentIndent >= 0 && spaces > contentIndent ? ' '.repeat(spaces - contentIndent) : '');
        if (!this.consumeBreak()) break;
        continue;
      }
      if (contentIndent === -1) {
        if (spaces <= parentIndent) {
          this.pos = lineStart;
          this.line = lineNum;
          this.col = 0;
          break;
        }
        contentIndent = spaces;
      } else if (spaces < contentIndent) {
        this.pos = lineStart;
        this.line = lineNum;
        this.col = 0;
        break;
      }
      const extraSpaces = ' '.repeat(spaces - contentIndent);
      const textStart = this.pos;
      while (this.pos < this.src.length && !isLineBreak(this.src[this.pos]!)) {
        this.pos++;
        this.col++;
      }
      lines.push(extraSpaces + this.src.slice(textStart, this.pos));
      this.consumeBreak();
    }

    let trailingEmpty = 0;
    while (lines.length > 0 && lines[lines.length - 1] === '') {
      lines.pop();
      trailingEmpty++;
    }
    if (lines.length === 0) {
      return chomp === 'keep' ? '\n'.repeat(trailingEmpty) : '';
    }

    let body: string;
    if (style === '|') {
      body = lines.join('\n');
    } else {
      body = '';
      for (let i = 0; i < lines.length; i++) {
        const cur = lines[i]!;
        if (i === 0) { body = cur; continue; }
        const prev = lines[i - 1]!;
        if (cur === '') {
          body += '\n';
        } else if (prev === '') {
          body += cur;
        } else if (cur.startsWith(' ') || cur.startsWith('\t') || prev.startsWith(' ') || prev.startsWith('\t')) {
          body += '\n' + cur;
        } else {
          body += ' ' + cur;
        }
      }
    }

    if (chomp === 'strip') return body;
    if (chomp === 'keep') return body + '\n'.repeat(trailingEmpty + 1);
    return body + '\n';
  }
}

/** Parse a YAML document string into plain JS values (objects, arrays,
 *  strings, numbers, booleans, null, UTC Date). Throws {@link YamlSyntaxError}
 *  with 0-based `mark.line` and `mark.column` on malformed YAML. */
export function parseYaml(source: string, lineOffset = 0): unknown {
  return new YamlParser(source, lineOffset).parseDocument();
}
