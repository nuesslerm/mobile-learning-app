'use dom';

import { createElement, useCallback, useRef } from 'react';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import type { DOMProps } from 'expo/dom';

type Frame = {
  output: string;
  snapshot: number;
  fontSize: number;
  cols: number;
  rows: number;
  theme: { background: string; foreground: string; cursor: string };
};

const tag = 'coding-agent-terminal';
type TerminalHost = HTMLElement & { terminalFrame: Frame };

function openTerminal(host: HTMLElement, theme: Frame['theme']) {
  const terminal = new Terminal({
    disableStdin: true,
    fontFamily: 'Menlo, monospace',
    cursorBlink: false,
    allowTransparency: false,
    scrollback: 5000,
    theme,
  });
  terminal.open(host);
  terminal.textarea?.setAttribute('aria-hidden', 'true');
  return terminal;
}

const sameTheme = (a: Frame['theme'] | undefined, b: Frame['theme']) => a?.background === b.background && a.foreground === b.foreground && a.cursor === b.cursor;

/** What brings a terminal showing `previous` to `current`: the new output alone where it only grew, else a reset and all of it. */
function writtenFor(previous: Frame | undefined, current: Frame): string {
  const grew = previous?.snapshot === current.snapshot && current.output.startsWith(previous.output);
  return grew ? current.output.slice(previous.output.length) : '\x1bc' + current.output;
}

if (typeof customElements !== 'undefined' && !customElements.get(tag)) {
  customElements.define(tag, class extends HTMLElement {
    private terminal?: Terminal;
    private pending?: Frame;
    private rendered?: Frame;

    set terminalFrame(frame: Frame) {
      this.pending = frame;
      this.renderFrame();
    }

    connectedCallback() {
      this.renderFrame();
    }

    disconnectedCallback() {
      this.terminal?.dispose();
      this.terminal = undefined;
      this.rendered = undefined;
    }

    private renderFrame() {
      const current = this.pending;
      if (!current || !this.isConnected) return;
      const terminal = (this.terminal ??= openTerminal(this, current.theme));
      const previous = this.rendered;
      if (previous?.fontSize !== current.fontSize) terminal.options.fontSize = current.fontSize;
      if (previous?.cols !== current.cols || previous?.rows !== current.rows) terminal.resize(current.cols, current.rows);
      if (!sameTheme(previous?.theme, current.theme)) terminal.options.theme = current.theme;
      if (previous?.snapshot !== current.snapshot || previous.output !== current.output) terminal.write(writtenFor(previous, current));
      this.rendered = current;
    }
  });
}

export default function TerminalScreen({ dom: _dom, ...frame }: Frame & { dom?: DOMProps }) {
  const latestFrame = useRef(frame);
  latestFrame.current = frame;
  const bindInitialFrame = useCallback((host: TerminalHost | null) => {
    if (host) host.terminalFrame = latestFrame.current;
  }, []);
  return createElement(tag, {
    'aria-label': 'Terminal output',
    ref: bindInitialFrame,
    terminalFrame: frame,
    style: { position: 'absolute', inset: 0, overflow: 'hidden', background: frame.theme.background },
  });
}
