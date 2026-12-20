import { useEffect, useRef, useState } from "react";
import { FolderTile } from "../../shared/FolderTile";
import { SiteTile } from "../../shared/SiteTile";
import { useRowSites } from "../library/libraryIcons";
import { collectors } from "./ipc";
import { collectorSites } from "./libraryFilter";
import type { CollectorItem } from "./types";

type Reads = Pick<CollectorItem, "homepage" | "hosts">;

/**
 * The logo of a collector: the icon of the site it reads, or the tile of the icons of the several
 * sites it reads, else the first letter of its name until an icon is known.
 */
export function CollectorIcon({ name, homepage, hosts }: Reads & { name: string }) {
  const tile = useRef<HTMLSpanElement>(null);
  const sites = useRowSites(collectorSites({ homepage, hosts }), tile);
  return (
    <span ref={tile} className="inline-flex shrink-0">
      {sites.length > 1 ? (
        <FolderTile members={sites} />
      ) : (
        <SiteTile name={name} icon={sites[0]?.icon} />
      )}
    </span>
  );
}

const NO_READS: Reads = { homepage: null, hosts: [] };

/**
 * A collector's logo where only its id and name are at hand (a tab, a widget group). What the
 * collector reads is asked for on every mount and whenever collectors change, never kept across
 * profiles: a collector of the same id in another profile may read other sites.
 */
export function CollectorIconById({ id, name }: { id: string; name: string }) {
  const [found, setFound] = useState<{ id: string; reads: Reads } | null>(null);
  useEffect(() => {
    let current = true;
    const load = () =>
      collectors
        .get(id)
        .then(({ item }) => current && setFound({ id, reads: item }))
        .catch(() => current && setFound(null));
    void load();
    const unlisten = collectors.onChanged(() => void load());
    return () => {
      current = false;
      void unlisten.then((stop) => stop());
    };
  }, [id]);
  const reads = found?.id === id ? found.reads : NO_READS;
  return <CollectorIcon name={name} homepage={reads.homepage} hosts={reads.hosts} />;
}
