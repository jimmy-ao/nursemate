export const languages = ['fr', 'en'] as const
export type Language = (typeof languages)[number]
export type PageName = 'home' | 'support' | 'privacy' | 'notFound'

interface PageContent {
  title: string
  intro: string
  sections: { title: string; body: string }[]
}

interface SiteContent {
  languageName: string
  skip: string
  navigation: string
  notice: string
  pages: Record<PageName, PageContent>
}

/**
 * Draft text for the build phase. The privacy policy needs legal review, a data
 * controller and contact details before release.
 */
export const content: Record<Language, SiteContent> = {
  fr: {
    languageName: 'Français',
    skip: 'Aller au contenu',
    navigation: 'Navigation principale',
    notice:
      'Version de démonstration : n’y saisissez aucune donnée réelle de patient.',
    pages: {
      home: {
        title: 'Vos soins à domicile, bien organisés',
        intro:
          'NurseMate est une application en cours de développement pour les infirmières et infirmiers libéraux, seuls ou en cabinet.',
        sections: [],
      },
      support: {
        title: 'Assistance',
        intro: 'L’application est en cours de développement.',
        sections: [
          {
            title: 'Je n’arrive pas à me connecter',
            body: 'Vérifiez votre adresse e-mail et votre mot de passe. Après cinq échecs, attendez quinze minutes avant de réessayer.',
          },
          {
            title: 'Nous contacter',
            body: 'Les coordonnées de l’assistance seront publiées ici avant la sortie de l’application.',
          },
        ],
      },
      privacy: {
        title: 'Confidentialité',
        intro:
          'Projet de politique de confidentialité pour la version de démonstration. La politique définitive sera publiée avant la sortie de l’application.',
        sections: [
          {
            title: 'Données utilisées',
            body: 'La version de démonstration ne contient que des données fictives : profils d’infirmiers et cabinets, patients et leurs informations de santé, traitements et soins planifiés, transmissions entre infirmiers, photos d’ordonnances, et le journal des accès.',
          },
          {
            title: 'Qui peut voir les données d’un patient',
            body: 'Seuls les infirmiers du cabinet qui suit le patient y ont accès. Chaque consultation ou modification est enregistrée dans un journal des accès.',
          },
          {
            title: 'Appareil photo et photos',
            body: 'L’application demande l’accès à l’appareil photo uniquement pour photographier une ordonnance. Elle retire la position et les autres métadonnées de la photo avant l’envoi, et ne l’enregistre ni dans votre photothèque ni dans iCloud.',
          },
          {
            title: 'Hébergement et sécurité',
            body: 'Les données sont chiffrées pendant leur transfert et leur stockage. Avant toute donnée réelle, elles seront hébergées en France chez un hébergeur certifié HDS (hébergeur de données de santé), et leurs sauvegardes resteront dans l’Union européenne.',
          },
          {
            title: 'Vos droits',
            body: 'Vous pouvez supprimer votre compte dans l’application, depuis Profil. Votre nom, vos coordonnées et votre identifiant sont alors effacés ; les soins que vous avez donnés restent dans le dossier des patients, comme l’exige le dossier de soins. Vous pourrez aussi accéder à vos données et les corriger : les modalités et le contact seront publiés ici avant la sortie de l’application.',
          },
          {
            title: 'Publicité et suivi',
            body: 'Nous n’utilisons ni publicité, ni outil de suivi, et nous ne vendons aucune donnée.',
          },
          {
            title: 'Ce site',
            body: 'Ce site ne dépose aucun cookie et n’utilise aucun outil de mesure d’audience.',
          },
        ],
      },
      notFound: {
        title: 'Page introuvable',
        intro: 'Cette page n’existe pas ou a été déplacée.',
        sections: [],
      },
    },
  },
  en: {
    languageName: 'English',
    skip: 'Skip to content',
    navigation: 'Main navigation',
    notice: 'Demo version: do not enter any real patient data.',
    pages: {
      home: {
        title: 'Home care visits, well organised',
        intro:
          'NurseMate is an app in development for self-employed nurses, working alone or in a practice.',
        sections: [],
      },
      support: {
        title: 'Support',
        intro: 'The app is in development.',
        sections: [
          {
            title: 'I can’t sign in',
            body: 'Check your email and password. After five failed attempts, wait fifteen minutes before trying again.',
          },
          {
            title: 'Contact us',
            body: 'Support contact details will be published here before the app is released.',
          },
        ],
      },
      privacy: {
        title: 'Privacy',
        intro:
          'Draft privacy policy for the demo version. The final policy will be published before the app is released.',
        sections: [
          {
            title: 'Data we use',
            body: 'The demo version holds only made-up data: nurse profiles and practices, patients and their health information, treatments and scheduled care, handover notes between nurses, photos of prescriptions, and an access log.',
          },
          {
            title: 'Who can see a patient’s data',
            body: 'Only the nurses of the practice caring for the patient. Every view or change is recorded in an access log.',
          },
          {
            title: 'Camera and photos',
            body: 'The app asks for the camera only to photograph a prescription. It removes the location and other metadata from the photo before sending it, and never saves it to your photo library or iCloud.',
          },
          {
            title: 'Hosting and security',
            body: 'Data is encrypted in transit and at rest. Before any real data, it will be hosted in France by a certified health data host (HDS), and its backups will stay in the European Union.',
          },
          {
            title: 'Your rights',
            body: 'You can delete your account in the app, from Profile. Your name, contact details and sign-in are then erased; the care you gave stays in the patients’ records, as the care record requires. You will also be able to see and correct your data: how to do so, and who to contact, will be published here before the app is released.',
          },
          {
            title: 'Advertising and tracking',
            body: 'We use no advertising and no tracking tools, and we never sell data.',
          },
          {
            title: 'This website',
            body: 'This website sets no cookies and uses no analytics.',
          },
        ],
      },
      notFound: {
        title: 'Page not found',
        intro: 'This page does not exist or has moved.',
        sections: [],
      },
    },
  },
}
