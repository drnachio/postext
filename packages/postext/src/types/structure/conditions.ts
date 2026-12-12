// Conditional content and variables (#1960): one Markdown source for the
// versions of a book (print and screen, student and teacher, regions,
// product variants). The config declares the axes a text varies on and the
// values of the book's variables; the Markdown only marks content with them
// (`:::when{…}`, `:when[…]{…}`, `when="…"`, `:var{name}`).

/** One axis a book varies on (`audience`, `region`, `product`…). */
export interface ConditionAxisConfig {
  /** The values the axis takes, in the order a picker lists them. */
  values: string[];
  /** The value a build takes when neither the active variant nor
   *  `conditions.active` sets the axis. Default: the first value. */
  default?: string;
  /** A label per value, for pickers and the review legend
   *  (`{ teacher: "Teacher's edition" }`). Default: the value itself. */
  labels?: Record<string, string>;
  /** A colour of the axis, for the review marks and the Sandbox legend. */
  color?: string;
  /** A label of the axis itself. Default: its name. */
  label?: string;
}

/** The values a build gives some axes, by axis name. */
export type ConditionValues = Record<string, string>;

/** The run a book is built for (`output`, a built-in axis): the canvas is
 *  the print preview, so `pdf` and `print` hold there too; `screen` holds
 *  in `html` and `epub`. */
export type ConditionOutput = 'pdf' | 'canvas' | 'html' | 'epub';

/** The versions of a book (#1960). */
export interface ConditionsConfig {
  /** The axes the book varies on, by name. `output` and `locale` are
   *  built in and set by the run. */
  axes?: Record<string, ConditionAxisConfig>;
  /** Named versions: a value for some axes each (`'teacher-eu': {
   *  audience: 'teacher', region: 'eu' }`). */
  variants?: Record<string, ConditionValues>;
  /** The version this build is: a variant's name, or values by axis. Axes
   *  it leaves out take their `default`. */
  active?: string | ConditionValues;
  /** The output of this run (the `output` axis). Set by the run: the CLI
   *  per command, the Sandbox per preview, the HTML viewer to `'html'`.
   *  Default `'pdf'`. */
  output?: ConditionOutput;
  /** Review every version at once (#1983): a proofreading view of the
   *  book, not a version of it. Each `:::when` branch, `when="…"` element
   *  and `:when[…]` phrase is kept, whether or not the active version shows
   *  it, and marked in its axis's colour (`axes.*.color`) with a label
   *  naming its condition: a side bar on blocks, a band on phrases. What
   *  the active version leaves out is set grey and struck through. The
   *  layout differs from every version's, since it holds them all.
   *  `'plain'` (#1985) keeps every version's text the same way but marks
   *  none of it: for a writer that marks it in a form of its own (the
   *  IDML export, which writes it as InDesign conditional text).
   *  Default `false`. */
  review?: boolean | 'plain';
}

/** A variable whose value depends on an axis: `{ $by: 'region', eu: '€24',
 *  us: '$26', $default: '—' }`. */
export interface VariableByAxis {
  $by: string;
  $default?: string;
  [value: string]: string | undefined;
}

/** The book's variables, by name (`:var{productName}` in the Markdown,
 *  `{var.productName}` in running heads and box designs). A value is
 *  Markdown text. */
export type VariablesConfig = Record<string, string | VariableByAxis>;

/** {@link ConditionsConfig} with the active values worked out. */
export interface ResolvedConditionsConfig {
  /** The declared axes (empty when none is). */
  axes: Record<string, ConditionAxisConfig>;
  variants: Record<string, ConditionValues>;
  /** The value of every axis in this build, `output` and `locale` among
   *  them (`locale` only when the book names one). */
  values: ConditionValues;
  /** The active variant's name, when `active` names one. */
  variant?: string;
  /** Every variable's value in this build. */
  variables: Record<string, string>;
  /** Variables declared with `$by` that have no value for this build. */
  variablesWithoutValue: string[];
  /** `active` names a variant the config does not declare. */
  unknownVariant?: string;
  /** Review every version at once (`ConditionsConfig.review`). */
  review?: boolean | 'plain';
  /** The variables declared with `$by`, and the axis each follows. */
  variablesByAxis?: Record<string, string>;
  /** One string for the whole state: what a parse memo keys on. */
  key: string;
}
