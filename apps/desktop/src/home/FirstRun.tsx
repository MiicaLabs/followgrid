import { AudioOrb } from "../components/AudioOrb";
import { Button } from "../components/Button";
import { CARD } from "../components/card";
import { RecDot } from "../components/RecDot";
import { t } from "../i18n";
import { RecordHint } from "./RecordHint";

/** No meeting yet: the one thing to do. */
export function FirstRun(props: { onRecord: (event: MouseEvent) => void }) {
  return (
    <div class={`${CARD} mx-auto mt-auto flex w-full max-w-141 flex-col items-center gap-4.5 p-11 text-center text-balance`}>
      <AudioOrb share={45} size={130} />
      <h1 class="text-section">{t().firstRun.title}</h1>
      <p>{t().firstRun.text}</p>
      <Button variant="solid" size="lg" onClick={props.onRecord}>
        <RecDot />
        {t().sidebar.newRecording}
      </Button>
      <RecordHint />
    </div>
  );
}
