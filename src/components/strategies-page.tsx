"use client";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  LuFilePlus,
  LuHistory,
  LuPencil,
  LuTrash2,
  LuUsers,
} from "react-icons/lu";
import { ChatMarkdown } from "@/components/agent-chat/markdown";
import { DeleteConfirmationDialog } from "@/components/delete-confirmation-dialog";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Textarea } from "@/components/ui/textarea";
import { useUnsavedChanges } from "@/hooks/use-unsaved-changes";
import { translateBackendError } from "@/lib/backend-errors";
import { formatTimeAgo } from "@/lib/relative-time";
import { showErrorToast, showSuccessToast } from "@/lib/toast-utils";
import { cn } from "@/lib/utils";
import type { BrowserProfile } from "@/types";

interface StrategySummary {
  id: string;
  title: string;
  updated_at: number;
  profile_ids: string[];
}

interface Strategy {
  id: string;
  title: string;
  content: string;
  updated_at: number;
}

interface StrategyVersion {
  saved_at: number;
  title: string;
}

interface StrategiesPageProps {
  isOpen: boolean;
  onClose: () => void;
  subPage?: boolean;
}

function ago(ms: number, language: string): string {
  return formatTimeAgo(
    Math.floor(ms / 1000),
    Math.floor(Date.now() / 1000),
    language,
  );
}

export function StrategiesPage({
  isOpen,
  onClose,
  subPage,
}: StrategiesPageProps) {
  const { t, i18n } = useTranslation();
  const [strategies, setStrategies] = useState<StrategySummary[]>([]);
  const [profiles, setProfiles] = useState<BrowserProfile[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [current, setCurrent] = useState<Strategy | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [changedElsewhere, setChangedElsewhere] = useState(false);
  const [history, setHistory] = useState<StrategyVersion[] | null>(null);
  const [preview, setPreview] = useState<{
    version: StrategyVersion;
    content: string;
  } | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);

  const editing = draft !== null;
  const dirty = editing && draft !== current?.content;

  const loadList = useCallback(async () => {
    try {
      const [list, allProfiles] = await Promise.all([
        invoke<StrategySummary[]>("list_strategies"),
        invoke<BrowserProfile[]>("list_browser_profiles"),
      ]);
      setStrategies(list);
      setProfiles(allProfiles);
      setSelectedId((id) =>
        id && list.some((s) => s.id === id) ? id : (list[0]?.id ?? null),
      );
    } catch (err) {
      showErrorToast(translateBackendError(t, err));
    }
  }, [t]);

  const loadCurrent = useCallback(
    async (id: string) => {
      try {
        setCurrent(await invoke<Strategy>("get_strategy", { id }));
        setChangedElsewhere(false);
      } catch (err) {
        showErrorToast(translateBackendError(t, err));
      }
    },
    [t],
  );

  useEffect(() => {
    if (isOpen) void loadList();
  }, [isOpen, loadList]);

  useEffect(() => {
    setHistory(null);
    setDraft(null);
    if (selectedId) void loadCurrent(selectedId);
    else setCurrent(null);
  }, [selectedId, loadCurrent]);

  // An agent edits strategies too: follow its changes, but never replace
  // text the person is typing.
  useEffect(() => {
    const off = listen("strategies-changed", () => {
      void loadList();
      if (!selectedId) return;
      if (editing) setChangedElsewhere(true);
      else void loadCurrent(selectedId);
    });
    return () => {
      void off.then((unlisten) => unlisten());
    };
  }, [selectedId, editing, loadList, loadCurrent]);

  const save = useCallback(async (): Promise<boolean> => {
    if (!current || draft === null) return true;
    setSaving(true);
    try {
      const saved = await invoke<Strategy>("update_strategy", {
        id: current.id,
        content: draft,
        baseUpdatedAt: current.updated_at,
      });
      setCurrent(saved);
      setDraft(null);
      setChangedElsewhere(false);
      setHistory(null);
      showSuccessToast(t("strategies.saved"));
      return true;
    } catch (err) {
      showErrorToast(translateBackendError(t, err));
      return false;
    } finally {
      setSaving(false);
    }
  }, [current, draft, t]);

  useUnsavedChanges("strategies", {
    dirty,
    save,
    discard: () => setDraft(null),
    label: t("strategies.title"),
  });

  const create = useCallback(async () => {
    try {
      const created = await invoke<Strategy>("create_strategy", {
        content: t("strategies.template"),
      });
      await loadList();
      setSelectedId(created.id);
      setCurrent(created);
      setDraft(created.content);
    } catch (err) {
      showErrorToast(translateBackendError(t, err));
    }
  }, [loadList, t]);

  const remove = useCallback(async () => {
    if (!current) return;
    try {
      await invoke("delete_strategy", { id: current.id });
      setDeleteOpen(false);
      setSelectedId(null);
      await loadList();
    } catch (err) {
      showErrorToast(translateBackendError(t, err));
    }
  }, [current, loadList, t]);

  const openHistory = useCallback(async () => {
    if (!current) return;
    try {
      setHistory(
        await invoke<StrategyVersion[]>("list_strategy_history", {
          id: current.id,
        }),
      );
    } catch (err) {
      showErrorToast(translateBackendError(t, err));
    }
  }, [current, t]);

  const openVersion = useCallback(
    async (version: StrategyVersion) => {
      if (!current) return;
      try {
        const content = await invoke<string>("get_strategy_version", {
          id: current.id,
          savedAt: version.saved_at,
        });
        setPreview({ version, content });
      } catch (err) {
        showErrorToast(translateBackendError(t, err));
      }
    },
    [current, t],
  );

  const restore = useCallback(async () => {
    if (!current || !preview) return;
    try {
      const restored = await invoke<Strategy>("restore_strategy_version", {
        id: current.id,
        savedAt: preview.version.saved_at,
      });
      setCurrent(restored);
      setPreview(null);
      setHistory(null);
      showSuccessToast(t("strategies.restored"));
    } catch (err) {
      showErrorToast(translateBackendError(t, err));
    }
  }, [current, preview, t]);

  const summary = strategies.find((s) => s.id === selectedId);
  const followers = useMemo(
    () => profiles.filter((p) => summary?.profile_ids.includes(p.id) ?? false),
    [profiles, summary],
  );

  const toggleProfile = useCallback(
    async (profile: BrowserProfile, follows: boolean) => {
      if (!current) return;
      try {
        await invoke("set_profile_strategy", {
          profileId: profile.id,
          strategyId: follows ? current.id : null,
        });
        await loadList();
      } catch (err) {
        showErrorToast(translateBackendError(t, err));
      }
    },
    [current, loadList, t],
  );

  const strategyOf = useCallback(
    (profileId: string) =>
      strategies.find((s) => s.profile_ids.includes(profileId)),
    [strategies],
  );

  return (
    <>
      <Dialog open={isOpen} onOpenChange={onClose} subPage={subPage}>
        <DialogContent className="flex h-[85vh] max-w-[min(80rem,calc(100%-4rem))] flex-col">
          {!subPage && (
            <DialogHeader>
              <DialogTitle>{t("strategies.title")}</DialogTitle>
              <DialogDescription>
                {t("strategies.description")}
              </DialogDescription>
            </DialogHeader>
          )}

          <div className="flex min-h-0 flex-1 gap-4">
            <aside className="flex w-64 shrink-0 flex-col gap-2">
              <Button
                variant="outline"
                size="sm"
                className="justify-start gap-2"
                onClick={() => void create()}
              >
                <LuFilePlus className="size-4" />
                {t("strategies.new")}
              </Button>
              <ScrollArea className="min-h-0 flex-1">
                <ul className="flex flex-col gap-1 pr-2">
                  {strategies.map((s) => (
                    <li key={s.id}>
                      <button
                        type="button"
                        onClick={() => setSelectedId(s.id)}
                        className={cn(
                          "w-full rounded-lg px-3 py-2 text-left transition-colors hover:bg-foreground/5",
                          s.id === selectedId && "bg-foreground/8",
                        )}
                      >
                        <span className="block truncate text-sm font-medium">
                          {s.title || t("strategies.untitled")}
                        </span>
                        <span className="block truncate text-xs text-muted-foreground">
                          {t("strategies.listMeta", {
                            count: s.profile_ids.length,
                            when: ago(s.updated_at, i18n.language),
                          })}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              </ScrollArea>
            </aside>

            <section className="flex min-w-0 flex-1 flex-col rounded-xl border border-border">
              {!current ? (
                <div className="m-auto max-w-sm p-6 text-center text-sm text-muted-foreground">
                  {t("strategies.empty")}
                </div>
              ) : (
                <>
                  <header className="flex shrink-0 flex-wrap items-center gap-2 border-b border-border px-4 py-2.5">
                    <h2 className="mr-auto truncate text-sm font-semibold">
                      {current.title || t("strategies.untitled")}
                    </h2>
                    {editing ? (
                      <>
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => setDraft(null)}
                          disabled={saving}
                        >
                          {t("common.buttons.cancel")}
                        </Button>
                        <Button
                          size="sm"
                          onClick={() => void save()}
                          disabled={saving || !dirty}
                        >
                          {t("common.buttons.save")}
                        </Button>
                      </>
                    ) : (
                      <>
                        <Popover>
                          <PopoverTrigger asChild>
                            <Button
                              variant="ghost"
                              size="sm"
                              className="gap-1.5"
                            >
                              <LuUsers className="size-4" />
                              {t("strategies.profiles", {
                                count: followers.length,
                              })}
                            </Button>
                          </PopoverTrigger>
                          <PopoverContent align="end" className="w-72 p-2">
                            <p className="px-2 pb-2 text-xs text-muted-foreground">
                              {t("strategies.profilesHint")}
                            </p>
                            <ScrollArea className="max-h-72">
                              <ul className="flex flex-col">
                                {profiles.map((profile) => {
                                  const follows = followers.some(
                                    (p) => p.id === profile.id,
                                  );
                                  const other = follows
                                    ? undefined
                                    : strategyOf(profile.id);
                                  return (
                                    <li key={profile.id}>
                                      <label
                                        htmlFor={`strategy-profile-${profile.id}`}
                                        className="flex cursor-pointer items-center gap-2 rounded-md px-2 py-1.5 text-sm hover:bg-foreground/5"
                                      >
                                        <Checkbox
                                          id={`strategy-profile-${profile.id}`}
                                          checked={follows}
                                          onCheckedChange={(checked) =>
                                            void toggleProfile(
                                              profile,
                                              checked === true,
                                            )
                                          }
                                        />
                                        <span className="truncate">
                                          {profile.name}
                                        </span>
                                        {other && (
                                          <span className="ml-auto truncate text-xs text-muted-foreground">
                                            {other.title}
                                          </span>
                                        )}
                                      </label>
                                    </li>
                                  );
                                })}
                              </ul>
                            </ScrollArea>
                          </PopoverContent>
                        </Popover>
                        <Button
                          variant="ghost"
                          size="sm"
                          className="gap-1.5"
                          onClick={() => void openHistory()}
                        >
                          <LuHistory className="size-4" />
                          {t("strategies.history")}
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          className="gap-1.5"
                          onClick={() => setDraft(current.content)}
                        >
                          <LuPencil className="size-4" />
                          {t("strategies.edit")}
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          aria-label={t("strategies.delete")}
                          onClick={() => setDeleteOpen(true)}
                        >
                          <LuTrash2 className="size-4" />
                        </Button>
                      </>
                    )}
                  </header>

                  {changedElsewhere && (
                    <p className="shrink-0 border-b border-border bg-warning/10 px-4 py-2 text-xs text-warning">
                      {t("strategies.changedElsewhere")}
                    </p>
                  )}

                  <div className="flex min-h-0 flex-1">
                    {editing ? (
                      <Textarea
                        value={draft ?? ""}
                        onChange={(event) => setDraft(event.target.value)}
                        spellCheck={false}
                        autoFocus
                        className="h-full min-h-0 flex-1 resize-none rounded-none border-0 font-mono text-xs leading-relaxed focus-visible:ring-0"
                      />
                    ) : (
                      <ScrollArea className="min-h-0 flex-1">
                        <ChatMarkdown text={current.content} className="p-5" />
                      </ScrollArea>
                    )}

                    {history && !editing && (
                      <aside className="flex w-60 shrink-0 flex-col border-l border-border">
                        <div className="flex items-center justify-between px-3 py-2">
                          <span className="text-xs font-medium">
                            {t("strategies.history")}
                          </span>
                          <Button
                            variant="ghost"
                            size="sm"
                            onClick={() => setHistory(null)}
                          >
                            {t("common.buttons.close")}
                          </Button>
                        </div>
                        <ScrollArea className="min-h-0 flex-1">
                          {history.length === 0 ? (
                            <p className="px-3 py-2 text-xs text-muted-foreground">
                              {t("strategies.noHistory")}
                            </p>
                          ) : (
                            <ul className="flex flex-col gap-0.5 px-1.5 pb-2">
                              {history.map((version) => (
                                <li key={version.saved_at}>
                                  <button
                                    type="button"
                                    onClick={() => void openVersion(version)}
                                    className="w-full rounded-md px-2 py-1.5 text-left hover:bg-foreground/5"
                                  >
                                    <span className="block text-xs">
                                      {new Date(
                                        version.saved_at,
                                      ).toLocaleString(i18n.language)}
                                    </span>
                                    <span className="block truncate text-xs text-muted-foreground">
                                      {version.title ||
                                        t("strategies.untitled")}
                                    </span>
                                  </button>
                                </li>
                              ))}
                            </ul>
                          )}
                        </ScrollArea>
                      </aside>
                    )}
                  </div>
                </>
              )}
            </section>
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={preview !== null} onOpenChange={() => setPreview(null)}>
        <DialogContent className="flex max-h-[80vh] max-w-2xl flex-col">
          <DialogHeader>
            <DialogTitle>
              {preview &&
                t("strategies.versionTitle", {
                  when: new Date(preview.version.saved_at).toLocaleString(
                    i18n.language,
                  ),
                })}
            </DialogTitle>
            <DialogDescription>{t("strategies.versionHint")}</DialogDescription>
          </DialogHeader>
          <ScrollArea className="min-h-0 flex-1 rounded-lg border border-border">
            {preview && <ChatMarkdown text={preview.content} className="p-4" />}
          </ScrollArea>
          <DialogFooter>
            <Button variant="ghost" onClick={() => setPreview(null)}>
              {t("common.buttons.close")}
            </Button>
            <Button onClick={() => void restore()}>
              {t("strategies.restore")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <DeleteConfirmationDialog
        isOpen={deleteOpen}
        onClose={() => setDeleteOpen(false)}
        onConfirm={remove}
        title={t("strategies.deleteTitle")}
        description={t("strategies.deleteDescription", {
          name: current?.title ?? "",
        })}
      />
    </>
  );
}
