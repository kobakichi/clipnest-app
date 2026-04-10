export type ContentKind = 'Text' | 'Image';
export type UnlistenFn = () => void;

export interface ClipItem {
  id: number;
  kind: ContentKind;
  preview: string;
  sourceApp: string | null;
  imagePath: string | null;
  createdAt: number; // Unix ms
  sizeBytes: number;
}

export type ClipContent =
  | { kind: 'Text'; content: string }
  | { kind: 'Image'; content: number[] };

export interface AppSettings {
  maxItems: number;
  maxAgeDays: number;
  hotkey: string;
}
