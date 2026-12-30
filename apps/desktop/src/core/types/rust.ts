// Written by src-tauri/tests/same_types.rs. Do not edit it here.

export type Kind = "picture" | "video" | "sound";

export type Format = "jpg" | "png" | "webp" | "avif" | "tiff" | "bmp" | "heic" | "gif" | "mp4" | "mkv" | "webm" | "mov" | "avi" | "mp3" | "m4a" | "wav" | "flac" | "ogg";

export type Season = "winter" | "summer";

/**
 * A value that is missing in the file, because it is new, gets its default.
 */
export type Settings = { season: Season, 
/**
 * Where new files go. `null` means next to each original.
 */
folder: string | null, 
/**
 * Off until asked for.
 */
sound: boolean, 
/**
 * From 0 to 1.
 */
volume: number, 
/**
 * The first page has been seen.
 */
welcomed: boolean, };

export type Start = { settings: Settings, 
/**
 * The page before this one stopped working, and its jobs were stopped.
 */
crashed: boolean, };

export type Trouble = "empty" | "unknown" | "folder" | "gone" | "too-many";

export type FoundFile = { path: string, name: string, bytes: number, 
/**
 * By its content. The name may promise something else.
 */
format: Format | null, 
/**
 * Why it cannot be converted.
 */
trouble: Trouble | null, };

export type Wish = { 
/**
 * Chosen by the page, so that no news can arrive before it knows the number.
 */
job: number, path: string, to: Format, smallest: boolean, 
/**
 * `null` means next to the original.
 */
folder: string | null, };

/**
 * What the person can do after a failure.
 */
export type NextStep = "again" | "other-format" | "other-copy" | "other-folder" | "ask-first" | "read-scan" | "engine" | "none";

export type JobState = { "is": "queued" } | { "is": "running", 
/**
 * Goes from 0 to 1, and stays 0 when the engine gives no number.
 */
share: number, } | { "is": "checking" } | { "is": "done", path: string, proof: string, notes: Array<string>, } | { "is": "failed", reason: string, next: NextStep, log: string, } | { "is": "cancelled" };

export type JobNews = { job: number, state: JobState, };

export type EngineId = "ffmpeg" | "imagemagick";

export type EngineFound = { id: EngineId, 
/**
 * `null` when it is missing or does not start.
 */
version: string | null, };

export type Engines = { list: Array<EngineFound>, 
/**
 * The graphics chip that makes videos, if there is one.
 */
chip: string | null, };

export type PastEnd = { "is": "done", path: string, 
/**
 * False when the new file has been moved or deleted.
 */
there: boolean, } | { "is": "failed", reason: string, } | { "is": "cancelled" };

/**
 * A job that has ended.
 */
export type PastJob = { id: number, input: string, 
/**
 * Seconds since 1970.
 */
ended: number, end: PastEnd, };

/**
 * Files over the window.
 */
export type Drag = { "is": "over" } | { "is": "gone" } | { "is": "dropped", paths: Array<string>, };
