import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { clearAiKey, errorMessage, getAiSettings, setAiKey, setAiSettings } from "../ipc";

type Profile = "local" | "byok";

const PROFILES = [
  { value: "local", label: "On this device" },
  { value: "byok", label: "With my own key (BYOK)" },
];

export function AiSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [profile, setProfile] = createSignal<Profile>("local");
  const [baseUrl, setBaseUrl] = createSignal("");
  const [model, setModel] = createSignal("");
  const [sttModel, setSttModel] = createSignal("");
  const [keyStored, setKeyStored] = createSignal(false);
  const [apiKey, setApiKey] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [saved, setSaved] = createSignal<string | null>(null);

  const show = (settings: AiSettingsDto) => {
    setProfile(settings.profile === "byok" ? "byok" : "local");
    setBaseUrl(settings.base_url ?? "");
    setModel(settings.model ?? "");
    setSttModel(settings.stt_model ?? "");
    setKeyStored(settings.key_stored);
  };

  onSettled(() => {
    getAiSettings()
      .then(show)
      .catch((failure) => setError(errorMessage(failure)))
      .finally(() => setLoaded(true));
  });

  const run = async (action: () => Promise<AiSettingsDto>, done: string) => {
    setSaved(null);
    try {
      show(await action());
      setError(null);
      setSaved(done);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const save = (event: SubmitEvent) => {
    event.preventDefault();
    const byok = profile() === "byok";
    void run(
      () =>
        setAiSettings(
          profile(),
          byok ? baseUrl() : null,
          byok ? model() : null,
          byok ? sttModel() : null,
        ),
      "Saved.",
    );
  };

  const saveKey = (event: SubmitEvent) => {
    event.preventDefault();
    void run(async () => {
      const settings = await setAiKey(apiKey());
      setApiKey("");
      return settings;
    }, "Key stored.");
  };

  const invalid = () => (error() ? "true" : undefined);
  const describedBy = () => (error() ? "ai-error" : undefined);

  return (
    <section class="ai-settings" aria-labelledby="ai-title">
      <h2 id="ai-title">AI profile</h2>
      <Show when={loaded()} fallback={<p role="status">Loading…</p>}>
        <form onSubmit={save}>
          <Field>
            <FieldLabel>Where AI runs</FieldLabel>
            <Select
              value={profile()}
              items={PROFILES}
              aria-describedby="ai-help"
              onValueChange={(value) => value !== null && setProfile(value as Profile)}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <For each={PROFILES}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
              </SelectContent>
            </Select>
          </Field>
          <Show when={profile() === "byok"}>
            <label>
              API base URL
              <Input
                type="text"
                value={baseUrl()}
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setBaseUrl}
              />
            </label>
            <label>
              Model
              <Input
                type="text"
                value={model()}
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setModel}
              />
            </label>
            <label>
              Speech-to-text model (optional)
              <Input
                type="text"
                value={sttModel()}
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setSttModel}
              />
            </label>
          </Show>
          <p id="ai-help" class="hint">
            The URL must be https, or http for this machine only. Local Strict blocks every call to
            your endpoint. With a speech-to-text model, each call is transcribed after it ends by
            sending its audio to your endpoint, unless a local speech model is installed.
          </p>
          <Button type="submit">Save</Button>
        </form>
        <form onSubmit={saveKey}>
          <label>
            API key
            <Input
              type="password"
              autocomplete="off"
              value={apiKey()}
              aria-invalid={invalid()}
              aria-describedby="ai-key-status"
              onValueChange={setApiKey}
            />
          </label>
          <p id="ai-key-status" class="hint">
            {keyStored()
              ? "A key is stored in the system keychain."
              : "No key stored. It is kept in the system keychain and never shown again."}
          </p>
          <Button type="submit">{keyStored() ? "Replace key" : "Save key"}</Button>
          <Show when={keyStored()}>
            <Button type="button" onClick={() => void run(clearAiKey, "Key removed.")}>
              Remove key
            </Button>
          </Show>
        </form>
        <Show when={error()}>
          {(message) => (
            <p id="ai-error" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <Show when={saved()}>
          {(message) => <p role="status">{message()}</p>}
        </Show>
      </Show>
    </section>
  );
}
