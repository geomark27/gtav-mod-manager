import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { open } from "@tauri-apps/plugin-dialog";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Mock } from "vitest";
import { ChangeFolderButton } from "./ChangeFolderButton";
import { makeInstallation, renderWithProviders } from "./testing";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
const openMock = open as unknown as Mock;

afterEach(() => {
  clearMocks();
  openMock.mockReset();
});

const ID = "0192f0e8-0000-7000-8000-000000000001";
const BUTTON = "Change the folder of GTA V Legacy (Steam)";

describe("ChangeFolderButton", () => {
  it("sends the chosen folder and says how many mods to restore", async () => {
    openMock.mockResolvedValue("E:/Games/GTA V");
    const calls: unknown[] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return { installation: makeInstallation({ rootPath: "E:/Games/GTA V" }), driftedMods: 2 };
    });
    renderWithProviders(<ChangeFolderButton installation={makeInstallation()} isActive />);
    await userEvent.click(screen.getByRole("button", { name: BUTTON }));
    await waitFor(() =>
      expect(calls).toContainEqual([
        "relocate_installation",
        { id: ID, rootPath: "E:/Games/GTA V" },
      ]),
    );
    expect(await screen.findByRole("status")).toHaveTextContent(
      "2 enabled mods are not in the new folder.",
    );
    expect(screen.getByRole("link", { name: "Restore them on the Mods page." })).toHaveAttribute(
      "href",
      "/mods",
    );
  });

  it("asks to set an inactive installation active before restoring", async () => {
    openMock.mockResolvedValue("E:/Games/GTA V");
    mockIPC(() => ({ installation: makeInstallation(), driftedMods: 1 }));
    renderWithProviders(<ChangeFolderButton installation={makeInstallation()} isActive={false} />);
    await userEvent.click(screen.getByRole("button", { name: BUTTON }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "1 enabled mod is not in the new folder. Set this installation active",
    );
    expect(screen.queryByRole("link")).not.toBeInTheDocument();
  });

  it("does not mention mods when none are missing", async () => {
    openMock.mockResolvedValue("E:/Games/GTA V");
    mockIPC(() => ({ installation: makeInstallation(), driftedMods: 0 }));
    renderWithProviders(<ChangeFolderButton installation={makeInstallation()} isActive />);
    await userEvent.click(screen.getByRole("button", { name: BUTTON }));
    expect(await screen.findByRole("status")).toHaveTextContent(
      "Folder changed. Scan it again on the Review page to see its files.",
    );
    expect(screen.getByRole("status")).not.toHaveTextContent("enabled mod");
  });

  it("does nothing when the picker is cancelled", async () => {
    openMock.mockResolvedValue(null);
    const calls: string[] = [];
    mockIPC((cmd) => {
      calls.push(cmd);
      return undefined;
    });
    renderWithProviders(<ChangeFolderButton installation={makeInstallation()} isActive />);
    await userEvent.click(screen.getByRole("button", { name: BUTTON }));
    await waitFor(() => expect(openMock).toHaveBeenCalled());
    expect(calls).toEqual([]);
  });

  it("shows why a folder was refused", async () => {
    openMock.mockResolvedValue("E:/Games/RDR2");
    mockIPC(() => {
      throw {
        code: "INVALID_INPUT",
        message: "This folder holds Red Dead Redemption 2, but this installation is GTA V Legacy.",
        hint: "Mods are tied to their edition. Add the folder as a new installation instead.",
        details: null,
      };
    });
    renderWithProviders(<ChangeFolderButton installation={makeInstallation()} isActive />);
    await userEvent.click(screen.getByRole("button", { name: BUTTON }));
    expect(
      await screen.findByText(
        "This folder holds Red Dead Redemption 2, but this installation is GTA V Legacy.",
      ),
    ).toBeInTheDocument();
  });
});
