import type { InstallationDto } from "../../bindings/InstallationDto";
import type { RemovalPreviewDto } from "../../bindings/RemovalPreviewDto";
import { Button } from "../../components/Button";
import { Modal } from "../../components/Modal";
import { formatBytes } from "../../lib/format";
import { ErrorMessage } from "./ErrorMessage";
import styles from "./Installations.module.css";
import { useRemovalPreview, useRemoveInstallation } from "./useInstallations";

function plural(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** The consequences of removing, one sentence each. */
export function removalLines(p: RemovalPreviewDto): string[] {
  const lines: string[] = [];
  if (p.mods > 0) {
    lines.push(`The app forgets ${plural(p.mods, "managed mod", "managed mods")}.`);
  }
  if (p.enabledMods > 0 && p.folderFound) {
    lines.push(
      `${plural(p.enabledMods, "enabled mod stays", "enabled mods stay")} in the game folder, no longer managed. To take them out first, disable them on the Mods page.`,
    );
  }
  if (p.profiles > 0) {
    lines.push(`${plural(p.profiles, "profile is", "profiles are")} deleted.`);
  }
  if (p.historyEntries > 0) {
    lines.push(`${plural(p.historyEntries, "history entry is", "history entries are")} deleted.`);
  }
  if (p.vaultFilesKept > 0) {
    lines.push(
      `${plural(p.vaultFilesKept, "stored copy", "stored copies")} (${formatBytes(p.vaultBytesKept)}) stay in the vault. You can free them later on the Vault page.`,
    );
  }
  return lines;
}

/** Confirms removing an installation from the app. Game files are never touched. */
export function RemoveInstallationDialog({
  installation,
  onClose,
}: {
  installation: InstallationDto;
  onClose: () => void;
}) {
  const preview = useRemovalPreview(installation.id);
  const remove = useRemoveInstallation();
  const lines = preview.data ? removalLines(preview.data) : [];

  return (
    <Modal
      open
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      dismissible={!remove.isPending}
      title={`Remove ${installation.displayName}`}
      description="Removing an installation only changes what the app knows. No file in the game folder is changed."
    >
      <div className={styles.dialogBody}>
        {preview.data && !preview.data.folderFound ? (
          <p className={styles.notice}>The folder of this installation was not found.</p>
        ) : null}
        {preview.isPending ? <p className={styles.muted}>Checking what will be removed…</p> : null}
        {preview.data && lines.length === 0 ? (
          <p>This installation has no mods, profiles or history.</p>
        ) : null}
        {lines.length > 0 ? (
          <ul className={styles.consequences}>
            {lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        ) : null}
        {preview.data ? <p>This cannot be undone. You can add the folder again later.</p> : null}
        {preview.error ? <ErrorMessage error={preview.error} /> : null}
        {remove.error ? <ErrorMessage error={remove.error} /> : null}
        <div className={styles.actions}>
          <Button onClick={onClose} disabled={remove.isPending}>
            Cancel
          </Button>
          <Button
            variant="danger"
            loading={remove.isPending}
            disabled={!preview.data}
            onClick={() => remove.mutate(installation.id, { onSuccess: onClose })}
          >
            Remove installation
          </Button>
        </div>
      </div>
    </Modal>
  );
}
