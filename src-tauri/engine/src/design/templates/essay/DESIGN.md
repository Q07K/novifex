# Design: Essay

For pages people read: articles, guides, documents, portfolios. Paper and ink. The words do the work, and the page keeps
out of their way.

## Rules

- All values come from `tokens.css`. Never write a raw colour, size or font.
- Headings use `--font-head` in regular weight, large, with `line-height: 1.25`. Everything else uses `--font`.
- Body text is 17px with `line-height: 1.8`. A line is at most 640px wide. Never set long text in the middle.
- Space does the parting: 80px between sections, 24px between paragraphs. A single 1px line (`--line`) where a section ends.
- `--accent` is for links and one small mark at a time. No coloured boxes, no shadows, no round corners, no icons for decoration.
- Pictures are as wide as the text or wider, and always have a line of text below in `--muted`.
- Korean breaks between words: `word-break: keep-all` on `body`. No italics for Korean.

## Page

One column. A short line in `--muted` (what this is, the date), the title, a lead in 20px, then the text. Notes stand
beside the text on wide screens and inside it on a phone. At the end: one next step, as a link.

## Parts

```css
body { background: var(--bg); color: var(--text); font: 400 var(--text-m)/1.8 var(--font); }
article { max-width: 640px; margin: 0 auto; padding: var(--space-80) var(--space-24); }
h1 { font: 400 var(--text-2xl)/1.25 var(--font-head); text-wrap: balance; }
h2 { margin: var(--space-80) 0 var(--space-16); font: 400 var(--text-xl)/1.35 var(--font-head); }
.lead { font-size: var(--text-l); line-height: 1.7; }
a { color: var(--accent); text-underline-offset: 4px; }
a:hover { color: var(--accent-hover); }
blockquote { margin: var(--space-48) 0; font: 400 var(--text-xl)/1.5 var(--font-head); }
figcaption { color: var(--muted); font-size: var(--text-s); }
:focus-visible { outline: 2px solid var(--accent); outline-offset: 4px; }
```
