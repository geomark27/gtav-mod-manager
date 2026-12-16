import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { RemovalPreviewDto } from "../../bindings/RemovalPreviewDto";
import { InstallationCard } from "./InstallationCard";
import { removalLines } from "./RemoveInstallationDialog";
import { makeInstallation, renderWithProviders } from "./testing";

afterEach(() => clearMocks());

const ID = "0192f0e8-0000-7000-8000-000000000001";

function preview(over: Partial<RemovalPreviewDto> = {}): RemovalPreviewDto {
  return {
    mods: 3,
    enabledMods: 2,
    profiles: 1,
    historyEntries: 12,
    vaultFilesKept: 5,
    vaultBytesKept: 2 * 1024 * 1024,
    folderFound: true,
    ...over,
  };
}

describe("removalLines", () => {
  it("names every consequence", () => {
    expect(removalLines(preview())).toEqual([
      "The app forgets 3 managed mods.",
      "2 enabled mods stay in the game folder, no longer managed. To take them out first, disable them on the Mods page.",
      "1 profile is deleted.",
      "12 history entries are deleted.",
      "5 stored copies (2.0 MB) stay in the vault. You can free them later on the Vault page.",
    ]);
  });

  it("does not mention files left in a folder that is gone", () => {
    const lines = removalLines(preview({ folderFound: false }));
    expect(lines.some((l) => l.includes("stay in the game folder"))).toBe(false);
  });

  it("is empty for an installation with nothing", () => {
    expect(
      removalLines(
        preview({
          mods: 0,
          enabledMods: 0,
          profiles: 0,
          historyEntries: 0,
          vaultFilesKept: 0,
          vaultBytesKept: 0,
        }),
      ),
    ).toEqual([]);
  });
});

describe("removing from the card", () => {
  it("shows the preview, then removes on confirm", async () => {
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      if (cmd === "installation_removal_preview") return preview({ folderFound: false });
      return undefined;
    });
    renderWithProviders(
      <InstallationCard installation={makeInstallation({ status: "missing" })} isActive />,
    );
    expect(screen.getByText(/use Change folder to keep your mods/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Remove GTA V Legacy (Steam)" }));
    expect(await screen.findByText("The app forgets 3 managed mods.")).toBeInTheDocument();
    expect(screen.getByText("The folder of this installation was not found.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Remove installation" }));
    await waitFor(() => expect(calls).toContainEqual(["remove_installation", { id: ID }]));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("cancel closes without removing", async () => {
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
      return cmd === "installation_removal_preview" ? preview() : undefined;
    });
    renderWithProviders(<InstallationCard installation={makeInstallation()} isActive={false} />);
    await userEvent.click(screen.getByRole("button", { name: "Remove GTA V Legacy (Steam)" }));
    await screen.findByText("The app forgets 3 managed mods.");
    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(calls).not.toContain("remove_installation");
  });

  it("keeps the dialog open and shows why removal was refused", async () => {
    mockIPC((cmd) => {
      if (cmd === "installation_removal_preview") return preview();
      throw {
        code: "RECOVERY_REQUIRED",
        message: "An interrupted operation on this installation has not been resolved yet.",
        hint: null,
        details: null,
      };
    });
    renderWithProviders(<InstallationCard installation={makeInstallation()} isActive={false} />);
    await userEvent.click(screen.getByRole("button", { name: "Remove GTA V Legacy (Steam)" }));
    await screen.findByText("The app forgets 3 managed mods.");
    await userEvent.click(screen.getByRole("button", { name: "Remove installation" }));
    expect(
      await screen.findByText(
        "An interrupted operation on this installation has not been resolved yet.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });
});
