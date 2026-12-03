export interface ResolutionInfo {
  width: number;
  height: number;
  frame_index: number;
  available_count: number;
}

export interface UsbError {
  error_type: "normal" | "device_unplugged" | "transfer_error" | "timeout" | "unknown";
  message: string;
  recoverable: boolean;
}

export interface UsbStatusExtended {
  connected: boolean;
  info?: string;
  disconnect_reason?: "normal" | "device_unplugged" | "transfer_error" | "timeout" | "unknown";
}

export interface ReconnectStatus {
  attempt: number;
  max_attempts: number;
  reconnecting: boolean;
  message?: string;
}

export interface CaptureResult {
  path: string;
  raw_path: string | null;
  size: number;
  raw_size: number;
  header_hex: string;
  format_hint: string;
  width: number;
  height: number;
}

/** Result of the `save_snapshot` command. */
export interface SavedSnapshot {
  /** Photo file name, e.g. `CleanScope_20261203_201205_042.jpg`. */
  file_name: string;
  /** `content://` URI on Android, file path on desktop. */
  location: string;
  /** JPEG size in bytes. */
  size: number;
}

export interface BuildInfo {
  version: string;
  git_hash: string;
  build_time: string;
  /** True for a debug build of the Rust backend, false for a release build. */
  debug: boolean;
}

export type ConnectionStatus = "disconnected" | "connecting" | "connected" | "reconnecting";

export interface UsbStatusEvent {
  status: string;
  detail?: string;
}
