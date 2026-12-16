import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { Link } from "react-router";
import type { AppError } from "../../bindings/AppError";
import type { InstallationDto } from "../../bindings/InstallationDto";
import { Button } from "../../components/Button";
import { toAppError } from "../../lib/ipc";
import { ErrorMessage } from "./ErrorMessage";
import styles from "./Installations.module.css";
import { useRelocateInstallation } from "./useInstallations";

/**
 * Lets the user pick the new folder of an installation (for example after reinstalling the
 * game on another drive). Mods, profiles and history are kept.
 */
export function ChangeFolderButton({
  installation,
  isActive,
}: {
  installation: InstallationDto;
  isActive: boolean;
}) {
  const relocate = useRelocateInstallation();
  const [pickError, setPickError] = useState<AppError | null>(null);
  const [picking, setPicking] = useState(false);

  const pick = async () => {
    setPickError(null);
    relocate.reset();
    setPicking(true);
    try {
      const folder = await open({ directory: true, multiple: false });
      if (typeof folder === "string") {
        relocate.mutate({ id: installation.id, rootPath: folder });
      }
    } catch (e) {
      setPickError(toAppError(e));
    } finally {
      setPicking(false);
    }
  };

  const error = pickError ?? relocate.error;
  const drifted = relocate.data?.driftedMods ?? 0;
  return (
    <>
      <Button
        loading={picking || relocate.isPending}
        onClick={() => void pick()}
        aria-label={`Change the folder of ${installation.displayName}`}
      >
        Change folder…
      </Button>
      {error ? (
        <div className={styles.fullRow}>
          <ErrorMessage error={error} />
        </div>
      ) : null}
      {relocate.data ? (
        <p className={styles.fullRow} role="status">
          Folder changed. Scan it again on the Review page to see its files.
          {drifted > 0 ? (
            <>
              {" "}
              {drifted === 1 ? "1 enabled mod is" : `${drifted} enabled mods are`} not in the new
              folder.{" "}
              {isActive ? (
                <Link to="/mods">Restore them on the Mods page.</Link>
              ) : (
                "Set this installation active, then restore them on the Mods page."
              )}
            </>
          ) : null}
        </p>
      ) : null}
    </>
  );
}
