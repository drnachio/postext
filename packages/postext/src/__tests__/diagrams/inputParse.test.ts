import { describe, it, expect } from 'vitest';
import { parseDiagram } from '../../diagrams/parse.js';
import type { GraphModel, SequenceModel } from '../../diagrams/model.js';

// #1969: Graphviz DOT, D2 and PlantUML read into the diagram model.
const read = (src: string, format: 'dot' | 'd2' | 'plantuml') => {
  const r = parseDiagram(src, format);
  if (!r.ok) throw new Error(`did not read: ${r.error}`);
  return r.diagram;
};

describe('Graphviz DOT', () => {
  it('reads nodes, chains, sets, defaults, attributes and clusters', () => {
    const d = read(`digraph G {
      label="Workflow"; rankdir=LR
      node [shape=box]
      a [label="Draft"]; b
      a -> b -> {c d} [label="go", style=dashed]
      subgraph cluster_x { label="Group"; e [shape=diamond]; f }
      e -> f [dir=back, arrowtail=odiamond, taillabel="1"]
      // a comment
      g [shape=ellipse, URL="https://example.com", class="critical"]
      /* block */ h [label=<<b>Bold</b><br/>line>]
    }`, 'dot');
    const g = d.model as GraphModel;
    expect(d.title).toBe('Workflow');
    expect(g.direction).toBe('LR');
    expect(g.nodes.map((n) => n.id)).toEqual(['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h']);
    expect(g.nodes[0]!.label).toBe('Draft');
    expect(g.nodes[0]!.shape).toBe('rect');
    expect(g.edges.map((e) => `${e.from}-${e.to}`)).toEqual(['a-b', 'b-c', 'b-d', 'e-f']);
    expect(g.edges[0]!.label).toBe('go');
    expect(g.edges[0]!.line).toBe('dotted');
    expect(g.edges[3]).toMatchObject({ start: 'openDiamond', end: 'none', startLabel: '1' });
    expect(g.groups).toEqual([expect.objectContaining({ label: 'Group' })]);
    expect(g.nodes.find((n) => n.id === 'e')).toMatchObject({ shape: 'diamond', group: g.groups[0]!.id });
    expect(g.nodes.find((n) => n.id === 'g')).toMatchObject({ shape: 'ellipse', link: 'https://example.com', classes: ['critical'] });
    expect(g.nodes.find((n) => n.id === 'h')!.label).toBe('Bold\nline');
  });

  it('draws an undirected graph without arrowheads, ellipses by default', () => {
    const g = read('graph { a -- b }', 'dot').model as GraphModel;
    expect(g.edges[0]!.end).toBe('none');
    expect(g.nodes[0]!.shape).toBe('ellipse');
  });

  it('reports layout attributes and looks the book sets', () => {
    const d = read(`digraph {
      fontname="Helvetica"; nodesep=0.5
      {rank=same; a; b}
      a:p1 -> b
      c [shape=star]
    }`, 'dot');
    expect(d.ignoredStyles).toEqual(['fontname']);
    expect(d.skipped.map((s) => s.text)).toEqual(['nodesep=0.5', 'rank=same', 'a:p1', 'shape=star']);
  });

  it('does not read what is not a graph', () => {
    expect(parseDiagram('flowchart LR\n A --> B', 'dot')).toMatchObject({ ok: false, error: 'unknown' });
  });
});

describe('D2', () => {
  it('reads shapes, labels, connections, chains and containers', () => {
    const d = read(`# comment
direction: right
a: Writer {shape: circle}
b: "Press" {
  style.fill: "#ffeecc"
  inner: Layout
  inner -> out: plates
}
a -> b.inner: send
c <-> d -- e
x.shape: cylinder
f -> b: to the group`, 'd2');
    const g = d.model as GraphModel;
    expect(g.direction).toBe('LR');
    expect(g.groups.map((x) => [x.id, x.label])).toEqual([['b', 'Press']]);
    expect(g.groups[0]!.style).toEqual({ fill: '#ffeecc' });
    const node = (id: string) => g.nodes.find((n) => n.id === id)!;
    expect(node('a')).toMatchObject({ label: 'Writer', shape: 'circle' });
    expect(node('b.inner')).toMatchObject({ label: 'Layout', group: 'b' });
    expect(node('x').shape).toBe('cylinder');
    const e = (from: string, to: string) => g.edges.find((x) => x.from === from && x.to === to)!;
    expect(e('b.inner', 'b.out').label).toBe('plates');
    expect(e('a', 'b.inner').label).toBe('send');
    expect(e('c', 'd')).toMatchObject({ start: 'arrow', end: 'arrow' });
    expect(e('d', 'e')).toMatchObject({ start: 'none', end: 'none' });
    // A connection to a container meets its first member.
    expect(e('f', 'b.inner').label).toBe('to the group');
  });

  it('reads sql_table shapes as compartment boxes', () => {
    const g = read(`users: {
  shape: sql_table
  id: int {constraint: primary_key}
  name: varchar
}`, 'd2').model as GraphModel;
    expect(g.nodes[0]!.shape).toBe('compartments');
    expect(g.nodes[0]!.compartments![0]!.map((r) => r.cells)).toEqual([['id', 'int', 'PK'], ['name', 'varchar']]);
  });

  it('reports what the subset leaves out', () => {
    const d = read(`vars: { x: 1 }
a.style.font-size: 20
(a -> b)[0].style.stroke: red
layers: { one: { a } }`, 'd2');
    expect(d.ignoredStyles).toEqual(['style.font-size']);
    expect(d.skipped.map((s) => s.line)).toEqual([1, 3, 4]);
  });
});

describe('PlantUML', () => {
  it('reads a sequence diagram: participants, arrows, activations, notes and fragments', () => {
    const d = read(`@startuml
title Review
actor Alice
participant "Long Name" as L
database DB
Alice -> L : hello
L --> Alice : ok
L ->> DB : async
DB <- Alice : back
Alice -> L ++ : call
return done
note over Alice, L : shared
note left of DB
  two
  lines
end note
alt good
  Alice -> L
else bad
  Alice ->x L : lost
end
group Batch
  Alice -\\ L : half
end
== Phase ==
@enduml`, 'plantuml');
    const m = d.model as SequenceModel;
    expect(d.title).toBe('Review');
    expect(m.participants.map((p) => [p.id, p.label, p.actor])).toEqual([['Alice', 'Alice', true], ['L', 'Long Name', false], ['DB', 'DB', false]]);
    const msgs = m.events.filter((e) => e.type === 'message');
    expect(msgs.map((e) => e.type === 'message' && [e.from, e.to, e.line, e.head])).toEqual([
      ['Alice', 'L', 'solid', 'arrow'],
      ['L', 'Alice', 'dotted', 'arrow'],
      ['L', 'DB', 'solid', 'open'],
      ['Alice', 'DB', 'solid', 'arrow'],
      ['Alice', 'L', 'solid', 'arrow'],
      ['L', 'Alice', 'dotted', 'arrow'],
      ['Alice', 'L', 'solid', 'arrow'],
      ['Alice', 'L', 'solid', 'cross'],
      ['Alice', 'L', 'solid', 'async'],
    ]);
    expect(m.events.some((e) => e.type === 'note' && e.side === 'left' && e.text === 'two\nlines')).toBe(true);
    expect(m.events.filter((e) => e.type === 'open').map((e) => e.type === 'open' && e.kind)).toEqual(['alt', 'group']);
    expect(d.skipped.map((s) => s.text)).toEqual(['== Phase ==']);
  });

  it('reads a class diagram: classes, members, relations, packages and notes', () => {
    const d = read(`@startuml
skinparam classAttributeIconSize 0
package shop {
abstract class Publication <<Entity>> {
  - title : String
  {static} + count : int
  {abstract} + pages() : int
  --
}
class Book extends Publication implements Printable
}
interface Printable
enum Format { PAPER, EBOOK }
Book "1" *-- "many" Chapter : contains >
Book ..> Format
note right of Book : sold here
@enduml`, 'plantuml');
    const g = d.model as GraphModel;
    expect(g.kind).toBe('class');
    expect(d.ignoredStyles).toEqual(['skinparam classAttributeIconSize']);
    const node = (id: string) => g.nodes.find((n) => n.id === id)!;
    expect(node('Publication').annotation).toBe('Entity');
    expect(node('Publication').compartments![0]!.map((r) => [r.text, !!r.underline])).toEqual([['- title : String', false], ['+ count : int', true]]);
    expect(node('Publication').compartments![1]![0]).toMatchObject({ text: '+ pages() : int', italic: true });
    expect(node('Publication').group).toBe('shop');
    expect(node('Printable').annotation).toBe('interface');
    expect(node('Format').compartments![0]!.map((r) => r.text)).toEqual(['PAPER', 'EBOOK']);
    const e = (from: string, to: string) => g.edges.find((x) => x.from === from && x.to === to)!;
    expect(e('Publication', 'Book')).toMatchObject({ start: 'triangle', line: 'solid' });
    expect(e('Printable', 'Book')).toMatchObject({ start: 'triangle', line: 'dotted' });
    expect(e('Book', 'Chapter')).toMatchObject({ start: 'diamond', startLabel: '1', endLabel: 'many', label: 'contains' });
    expect(e('Book', 'Format')).toMatchObject({ end: 'openArrow', line: 'dotted' });
    expect(g.notes).toEqual([{ target: 'Book', side: 'right', text: 'sold here' }]);
  });

  it('names the PlantUML diagrams it does not draw', () => {
    expect(parseDiagram('@startmindmap\n* a\n@endmindmap', 'plantuml')).toMatchObject({ ok: false, error: 'unsupported', type: 'mindmap' });
    expect(parseDiagram('@startuml\nstart\n:step;\nstop\n@enduml', 'plantuml')).toMatchObject({ ok: false, error: 'unsupported', type: 'activity' });
  });
});
