// Hosts may still provide any of the translated 1.x labels. Replace
// only the processor credit in those labels, preserving the CSL notice
// and any custom wording. A checkout can still run citeproc-js.
export function citationAttribution(label: string, packaged: boolean): string {
  return packaged
    ? label.replace(/citeproc-js ?[(（]Frank Bennett[,،，、] ?CPAL 1\.0[)）]/u, 'Postext')
    : label;
}
