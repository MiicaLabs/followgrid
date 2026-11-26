import { mergeAttributes, Node } from "@tiptap/core";
import { buildPlayLink, formatTimestamp, parsePlayLink } from "./play-link";

export const TIMESTAMP_CITATION = "timestampCitation";

export const TimestampCitation = Node.create({
  name: TIMESTAMP_CITATION,
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,

  addAttributes() {
    return {
      meetingId: {
        default: null,
        rendered: false,
        parseHTML: (el: HTMLElement) => parsePlayLink(el.getAttribute("href") ?? "")?.meetingId ?? null,
      },
      seconds: {
        default: null,
        rendered: false,
        parseHTML: (el: HTMLElement) => parsePlayLink(el.getAttribute("href") ?? "")?.seconds ?? null,
      },
    };
  },

  parseHTML() {
    return [
      {
        tag: 'a[href^="followgrid://play/"]',
        // Reject malformed links so they fall back to plain text instead of a broken atom.
        getAttrs: (el) => (parsePlayLink((el as HTMLElement).getAttribute("href") ?? "") ? {} : false),
      },
    ];
  },

  renderHTML({ node, HTMLAttributes }) {
    const { meetingId, seconds } = node.attrs as { meetingId: string; seconds: number };
    return [
      "a",
      mergeAttributes(HTMLAttributes, {
        href: buildPlayLink(meetingId, seconds),
        "data-type": "timestamp-citation",
      }),
      formatTimestamp(seconds),
    ];
  },

  renderText({ node }) {
    return formatTimestamp(node.attrs["seconds"] as number);
  },
});
