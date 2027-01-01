/** Enable Banking names the key file after the application it belongs to. */
export const applicationIn = (file: string) => file.match(/^[\da-f]{8}(-[\da-f]{4}){3}-[\da-f]{12}\b/i)?.[0];
