export class EditorDestroyedError extends Error {
  constructor() {
    super("The editor has been destroyed");
    this.name = "EditorDestroyedError";
  }
}

export class InvalidPlayLinkError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "InvalidPlayLinkError";
  }
}

export class InvalidDocumentError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "InvalidDocumentError";
  }
}
