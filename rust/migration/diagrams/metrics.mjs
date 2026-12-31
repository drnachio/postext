/** Widths that depend on the letters, the weight and the slope only. */
export function measure(text, face) {
  let units = 0;
  for (let i = 0; i < text.length; i++) units += ((text.charCodeAt(i) % 7) + 4) / 12;
  return units * face.size * (face.weight >= 600 ? 1.1 : 1) * (face.italic ? 0.98 : 1);
}
