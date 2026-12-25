const SIDE = 512;
const QUALITY = 0.85;

export function middleOf(width: number, height: number) {
  const side = Math.min(width, height);
  return { x: (width - side) / 2, y: (height - side) / 2, side };
}
/** The middle of a photo, small and as a data URL. Drawing it anew leaves behind what the camera wrote into the file, such as the place. Nothing comes back for a file the browser cannot open. */
export async function portraitFrom(file: Blob): Promise<string | undefined> {
  const picture = await createImageBitmap(file).catch(() => undefined);
  if (!picture) return;
  const canvas = Object.assign(document.createElement("canvas"), { width: SIDE, height: SIDE });
  const pen = canvas.getContext("2d")!;
  // What is transparent would turn black in a JPEG.
  pen.fillStyle = "#fff";
  pen.fillRect(0, 0, SIDE, SIDE);
  pen.imageSmoothingQuality = "high";
  const { x, y, side } = middleOf(picture.width, picture.height);
  pen.drawImage(picture, x, y, side, side, 0, 0, SIDE, SIDE);
  picture.close();
  return canvas.toDataURL("image/jpeg", QUALITY);
}
