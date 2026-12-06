/**
 * Browser speech recognition (microphone input) for hands-free conversation.
 *
 * Uses the Web Speech API where the browser provides it (best in Chrome and
 * Edge; Firefox has none). Recognition runs in the browser vendor's speech
 * service — Miyori never receives raw audio. Everything fails soft: callers
 * check `speechRecognitionSupported()` and keep text chat fully functional.
 */

export type SpeechRecognitionAlternativeLike = { transcript: string };

export type SpeechRecognitionResultLike = {
  isFinal: boolean;
  [index: number]: SpeechRecognitionAlternativeLike;
};

export type SpeechRecognitionEventLike = {
  results: ArrayLike<SpeechRecognitionResultLike>;
};

export type SpeechRecognitionErrorEventLike = { error: string };

export type SpeechRecognitionLike = {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  onresult: ((event: SpeechRecognitionEventLike) => void) | null;
  onend: (() => void) | null;
  onerror: ((event: SpeechRecognitionErrorEventLike) => void) | null;
  start: () => void;
  stop: () => void;
  abort: () => void;
};

type SpeechRecognitionCtor = new () => SpeechRecognitionLike;

function recognitionCtor(): SpeechRecognitionCtor | null {
  if (typeof window === "undefined") return null;
  const candidate =
    (window as unknown as Record<string, unknown>).SpeechRecognition ??
    (window as unknown as Record<string, unknown>).webkitSpeechRecognition;
  return typeof candidate === "function" ? (candidate as SpeechRecognitionCtor) : null;
}

export function speechRecognitionSupported(): boolean {
  return recognitionCtor() !== null;
}

/** Creates a recognizer for the current browser language, or null. */
export function createSpeechRecognition(): SpeechRecognitionLike | null {
  const Ctor = recognitionCtor();
  if (!Ctor) return null;
  const recognition = new Ctor();
  recognition.lang = typeof navigator !== "undefined" ? navigator.language : "en-US";
  recognition.continuous = true;
  recognition.interimResults = true;
  return recognition;
}

/** Extracts final and interim text from a recognition result event. */
export function transcriptFromEvent(event: SpeechRecognitionEventLike): {
  finalText: string;
  interimText: string;
} {
  let finalText = "";
  let interimText = "";
  for (let index = 0; index < event.results.length; index += 1) {
    const result = event.results[index];
    const transcript = result?.[0]?.transcript ?? "";
    if (result?.isFinal) finalText += transcript;
    else interimText += transcript;
  }
  return { finalText: finalText.trim(), interimText: interimText.trim() };
}
