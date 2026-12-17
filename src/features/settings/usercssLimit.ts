/** The most a UserCSS file the app reads, in bytes; the converter refuses anything larger. */
export const USERCSS_MAX_BYTES = 256 * 1024;

/** Whether a chosen file is small enough to read at all. */
export const usercssFileFits = (fileBytes: number): boolean => fileBytes <= USERCSS_MAX_BYTES;
