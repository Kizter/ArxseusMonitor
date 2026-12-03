import { useState } from "react";

import { askPc } from "../lib/ipc";
import { levelText } from "../lib/levelStyles";
import { findingText, useTranslator } from "../lib/text";
import type { Answer, Language, Snapshot } from "../lib/types";
import { LevelGlyph } from "./Icons";
import { ActionList, Button, ErrorNote, FindingList, Loading, Note, Section } from "./ui";

type Props = { language: Language; snapshot: Snapshot | null };

const QUICK = ["why_slow", "top_ram", "gpu_temp_up", "game_ready"] as const;

export function AskPanel({ language, snapshot }: Props) {
  const { t } = useTranslator(language);
  const [text, setText] = useState("");
  const [answer, setAnswer] = useState<Answer | null>(null);
  const [question, setQuestion] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const ready = snapshot !== null;

  const ask = async (payload: string, shown: string) => {
    setBusy(true);
    setError(null);
    setQuestion(shown);
    try {
      setAnswer(await askPc(payload));
    } catch (reason) {
      setAnswer(null);
      setError(String(reason));
    } finally {
      setBusy(false);
    }
  };

  const submit = () => {
    const trimmed = text.trim();
    if (trimmed) void ask(trimmed, trimmed);
  };

  return (
    <div className="flex flex-col gap-3">
      <Note>{t("ask.offline")}</Note>

      <Section title={t("ask.quick")}>
        <div className="flex flex-col gap-1.5">
          {QUICK.map((intent) => (
            <Button
              key={intent}
              disabled={!ready || busy}
              onClick={() => void ask(`@${intent}`, t(`ask.q.${intent}`))}
            >
              <span className="block text-left">{t(`ask.q.${intent}`)}</span>
            </Button>
          ))}
        </div>

        <label htmlFor="ask-input" className="mt-3 block text-sm font-semibold">
          {t("ask.custom")}
        </label>
        <div className="mt-1.5 flex gap-2">
          <input
            id="ask-input"
            type="text"
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter") submit();
            }}
            placeholder={t("ask.placeholder")}
            className="min-w-0 flex-1 rounded-md border border-line-strong bg-canvas px-2.5 py-1.5 text-sm text-ink focus:border-accent focus:ring-2 focus:ring-accent focus:outline-none"
          />
          <Button primary onClick={submit} disabled={!ready || busy || text.trim() === ""}>
            {t("ask.send")}
          </Button>
        </div>
      </Section>

      {busy ? <Loading>{t("ask.thinking")}</Loading> : null}
      {error ? <ErrorNote>{t("common.error", { error })}</ErrorNote> : null}

      {answer && !busy ? (
        <section aria-labelledby="answer-heading" className="overflow-hidden rounded-md border border-line">
          <div className="border-b border-line bg-surface px-3 py-1.5">
            <p className="text-sm text-muted">{t("ask.youAsked")}</p>
            <h2 id="answer-heading" className="text-sm font-semibold">
              {question}
            </h2>
          </div>
          <div className="px-3 py-2.5" role="status">
            <div className="flex items-start gap-2">
              <LevelGlyph level={answer.level} className={`mt-0.5 h-5 w-5 shrink-0 ${levelText[answer.level]}`} />
              <p className="text-base font-semibold">
                {findingText(t, { key: answer.headline, level: answer.level, params: answer.headlineParams })}
              </p>
            </div>
            {answer.findings.length > 0 ? (
              <div className="mt-2.5">
                <FindingList findings={answer.findings} t={t} />
              </div>
            ) : null}
            <ActionList actions={answer.actions} t={t} />
          </div>
        </section>
      ) : null}
    </div>
  );
}
