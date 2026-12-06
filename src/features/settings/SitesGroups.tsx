import { useApp } from "../../app/store";
import { useT } from "../../i18n/useT";
import { CollectorLibraryLink } from "../collectors/CollectorLibraryLink";
import { CollectorsLink, CollectorWidgetsLink } from "../collectors/CollectorsLink";
import { useCanShare } from "../library/useCanShare";
import { RecipesLink } from "./RecipesScreen";
import { Group, LinkRow, Section } from "./ui";

/** Everything about recipes in one card: yours, the built-in library, and sharing one. */
export function RecipeGroup() {
  const openSheet = useApp((s) => s.openSheet);
  const canShare = useCanShare();
  const t = useT();

  return (
    <Section title={t("recipes.title")}>
      <Group>
        <RecipesLink />
        <LinkRow
          title={t("library.title")}
          note={t("library.linkNote")}
          onClick={() => openSheet("library")}
        />
        {canShare && (
          <LinkRow
            title={t("shareRecipe.link")}
            note={t("shareRecipe.linkNote")}
            onClick={() => openSheet("share-recipe")}
          />
        )}
      </Group>
    </Section>
  );
}

/** Everything about collectors in one card: yours, the built-in library, widgets, and sharing one. */
export function CollectorGroup() {
  const openSheet = useApp((s) => s.openSheet);
  const canShare = useCanShare();
  const t = useT();

  return (
    <Section title={t("collectors.title")}>
      <Group>
        <CollectorsLink />
        <CollectorLibraryLink />
        <CollectorWidgetsLink />
        {canShare && (
          <LinkRow
            title={t("shareCollector.link")}
            note={t("shareCollector.linkNote")}
            onClick={() => openSheet("share-collector")}
          />
        )}
      </Group>
    </Section>
  );
}
