/** Shown on the homepage. Lives in <idea>/meta.ts so the gallery never loads idea code. */
export interface IdeaMeta {
  title: string;
  date: string; // ISO date the idea was journaled
  description: string;
  tags?: string[];
  /** Width the gallery renders `?preview=1` at before scaling it to the card (default 1280, 16:10). Smaller = bigger type. */
  previewWidth?: number;
}

export interface IdeaHandle {
  dispose(): void;
}

/** Every idea exports `mount` from <idea>/index.ts. Draw only inside `target`. */
export type Mount = (target: HTMLElement, options?: Record<string, string>) => IdeaHandle;
