import type { Metadata } from "next";
import { LegalPage, type LegalSection } from "@/components/marketing/legal-page";

export const metadata: Metadata = {
  title: "Terms of service",
  description:
    "Terms for using the PaperTrail document desk reference implementation, covering accounts, uploaded content, acceptable use and warranties.",
};

const sections: LegalSection[] = [
  {
    id: "acceptance",
    title: "Acceptance of these terms",
    content: (
      <>
        <p>
          These terms govern use of the PaperTrail document desk. By creating an account, signing in, or
          uploading a document, you agree to them on behalf of yourself and, where applicable, the
          organisation operating this instance.
        </p>
        <p>
          If you do not agree, do not use the service. If you are using it for an employer or client,
          you confirm you have authority to accept these terms for them.
        </p>
      </>
    ),
  },
  {
    id: "service",
    title: "The service",
    content: (
      <>
        <p>
          PaperTrail accepts documents, extracts structured values, runs validation and duplicate checks,
          supports human review, and generates CSV exports. It is provided as a self-hostable reference
          implementation.
        </p>
        <p>
          The service is not a bookkeeping system of record, a tax advisor, a payment processor, or a
          substitute for professional review. Extracted values can be wrong; a person must verify them.
          Approving a document records a human decision, not a guarantee of accuracy.
        </p>
      </>
    ),
  },
  {
    id: "accounts",
    title: "Accounts and workspace access",
    content: (
      <>
        <ul>
          <li>Provide accurate account details and keep your credentials confidential.</li>
          <li>
            You are responsible for activity under your account and for the people you invite or whose
            membership an operator manages.
          </li>
          <li>
            Roles are enforced by the API. Do not attempt to bypass workspace isolation or act outside
            your assigned role.
          </li>
          <li>
            Notify the operator promptly if you believe your account or a workspace has been
            compromised.
          </li>
        </ul>
        <p>
          Email invitations are not implemented in this build. Membership is managed by an operator or
          workspace owner/admin for people who already have accounts.
        </p>
      </>
    ),
  },
  {
    id: "content",
    title: "Your content and permissions",
    content: (
      <>
        <p>
          You keep ownership of the documents you upload and the data you enter. You grant the operator a
          limited licence to store, process, display and export that content solely to provide the
          service to your workspace.
        </p>
        <p>
          You confirm that you have the rights and lawful basis needed to upload each document, including
          any personal data it contains about other people. Do not upload content you are not permitted
          to process.
        </p>
        <p>
          Human corrections are stored alongside the original extracted value and are not silently
          overwritten by later processing. Audit events describing decisions are retained even if a
          document is later deleted.
        </p>
      </>
    ),
  },
  {
    id: "acceptable-use",
    title: "Acceptable use",
    content: (
      <>
        <p>You must not:</p>
        <ul>
          <li>Upload malware, unlawful content, or material you lack the right to process.</li>
          <li>Attempt to access another workspace, another user&apos;s documents, or private storage keys.</li>
          <li>Probe, scan or overload the service, or evade rate limits and authentication controls.</li>
          <li>Use the service to build a competing dataset by scraping other users&apos; content.</li>
          <li>Misrepresent extracted or demo data as verified, certified or audited output.</li>
          <li>Remove ownership notices or use the service in breach of applicable law.</li>
        </ul>
        <p>
          The operator may suspend access for abuse, security risk or legal necessity. Where practical,
          the reason will be recorded.
        </p>
      </>
    ),
  },
  {
    id: "availability",
    title: "Availability and changes",
    content: (
      <>
        <p>
          This build provides no uptime commitment, support SLA or disaster-recovery guarantee. Features
          may change, and processing depends on system OCR tools, database availability and, where
          configured, a third-party AI provider.
        </p>
        <p>
          Demo workspaces contain fictional documents generated for evaluation. They are labelled in the
          interface and must not be treated as real records.
        </p>
      </>
    ),
  },
  {
    id: "warranty",
    title: "Disclaimer of warranties",
    content: (
      <p>
        To the maximum extent permitted by law, the service is provided <strong>as is</strong> and{" "}
        <strong>as available</strong>, without warranties of merchantability, fitness for a particular
        purpose, accuracy, non-infringement or uninterrupted operation. No certification or regulatory
        compliance is claimed. You are responsible for validating outputs before relying on them.
      </p>
    ),
  },
  {
    id: "liability",
    title: "Limitation of liability",
    content: (
      <>
        <p>
          To the maximum extent permitted by law, the operator and contributors are not liable for
          indirect, incidental, special, consequential or punitive damages, or for lost profits,
          revenue, data or goodwill arising from use of the service.
        </p>
        <p>
          Where liability cannot be excluded, it is limited to the amount the operator actually charged
          for the service in the twelve months before the claim — which, for this self-hosted build, may
          be zero. Some jurisdictions do not allow certain exclusions, so parts of this section may not
          apply to you.
        </p>
      </>
    ),
  },
  {
    id: "termination",
    title: "Termination",
    content: (
      <>
        <p>
          You may stop using the service at any time. The operator may suspend or end access for breach
          of these terms, security risk, or operational reasons.
        </p>
        <p>
          On termination, documents and workspace data may be deleted according to the operator&apos;s
          retention policy. Append-only audit events may be retained to preserve accountability, and
          backups may persist for a limited period.
        </p>
      </>
    ),
  },
  {
    id: "changes",
    title: "Changes to these terms",
    content: (
      <p>
        These terms may be updated as the software changes. The &ldquo;last updated&rdquo; date reflects
        the current version. Continued use after a change means you accept the revised terms. Material
        changes should be communicated through the operator&apos;s usual channel.
      </p>
    ),
  },
  {
    id: "contact",
    title: "Contact",
    content: (
      <p>
        This is a self-hosted deployment, so there is no central PaperTrail support desk. Questions about
        these terms, data handling or account access should go to the operator of this instance through
        the channel they provided. No contact address is fabricated on this page.
      </p>
    ),
  },
];

export default function TermsPage() {
  return (
    <LegalPage
      eyebrow="Using the desk"
      title="Terms of service"
      summary="The rules for using this PaperTrail deployment, written to match what the software actually does — including the limits it does not hide."
      updated="October 2026"
      notice={
        <>
          These terms are a template for a self-hosted reference implementation, not legal advice. They
          are not a negotiated contract and may not fit a regulated deployment. Have qualified counsel
          review and adapt them before production use.
        </>
      }
      sections={sections}
    />
  );
}
